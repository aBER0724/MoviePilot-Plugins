"""微信公众号订阅插件。

通过微信公众号服务器回调接收粉丝消息，发送「搜 片名」即可搜索并添加 MoviePilot 订阅。
"""

from __future__ import annotations

import asyncio
import base64
import hashlib
import hmac
import json
import re
import secrets
import threading
import time
from collections import OrderedDict
from concurrent.futures import Future, ThreadPoolExecutor
from enum import Enum
from typing import Any, Dict, List, Optional, Set, Tuple
from urllib.parse import quote, urlencode, urlparse

from apscheduler.triggers.interval import IntervalTrigger
from fastapi import Request
from fastapi.responses import Response

from app.chain.media import MediaChain
from app.chain.mediaserver import MediaServerChain
from app.chain.recommend import RecommendChain
from app.chain.subscribe import SubscribeChain
from app.schemas.types import MediaSource, MediaType, MessageType
from app.sdk.logging import logger
from app.sdk.media import MetaInfo
from app.sdk.network import RequestUtils
from app.sdk.plugin import _PluginBase
from app.sdk.queries import list_subscriptions
from app.sdk.services import MediaServerHelper

from .protocol import (
    MAX_XML_BYTES,
    REPLY_MAX_BYTES,
    build_text_reply,
    parse_emby_command,
    parse_message_xml,
    parse_search_command,
    parse_selection,
    truncate_utf8,
    verify_signature,
)


class WechatSubscribe(_PluginBase):
    """公众号点片订阅插件。"""

    # 插件元数据
    plugin_name = "公众号订阅"
    plugin_desc = "在微信公众号里发送「搜 片名」搜索并添加 MoviePilot 订阅，支持候选编号、季数选择，以及通过 Wizarr 完成 Emby 注册、自动关联 OpenID 授权订阅并发送注册通知；提供 Emby 门户（H5 与微信小程序）查看订阅、浏览媒体库及搜索订阅。"
    plugin_icon = "Wechat_A.png"
    plugin_version = "1.0.5"
    plugin_author = "aber0724"
    author_url = "https://github.com/aber0724"
    plugin_config_prefix = "wechatsubscribe_"
    plugin_order = 38
    auth_level = 1

    # 运行时常量
    SYNC_REPLY_TIMEOUT = 4.0
    PENDING_TTL = 120.0
    LAST_RESULT_TTL = 3600.0
    SEEN_TTL = 300.0
    EMBY_NOTIFY_INTERVAL = 60
    EMBY_LINK_LABEL_PREFIX = "公众号 "
    EMBY_AUTH_TTL = 600.0
    EMBY_AUTH_MAX_FAILURES = 5
    EMBY_AUTH_FAILURE_WINDOW = 600.0
    REPLY_MAX_BYTES = REPLY_MAX_BYTES
    PORTAL_BIND_TTL = 300.0
    PORTAL_SESSION_TTL = 30 * 24 * 3600.0
    PORTAL_LOGIN_FAILURE_LIMIT = 10
    PORTAL_LOGIN_FAILURE_WINDOW = 600.0
    PORTAL_PAGE_SIZE = 100
    PORTAL_MAX_SESSIONS = 300
    PORTAL_TRENDING_CACHE_TTL = 600.0
    PORTAL_TRENDING_LIMIT = 24
    PORTAL_API_PREFIX = "/api/v1/plugin/WechatSubscribe"
    USERNAME = "公众号订阅"
    WECHAT_API_BASE = "https://api.weixin.qq.com"
    SEARCH_SOURCES: Tuple[MediaSource, ...] = (MediaSource.TMDB, MediaSource.Douban)

    # 配置属性
    _enabled: bool = False
    _token: str = ""
    _appid: str = ""
    _appsecret: str = ""
    _mini_appid: str = ""
    _mini_appsecret: str = ""
    _wechat_proxy: str = ""
    _wechat_use_system_proxy: bool = False
    _openids: Set[str] = set()
    _max_results: int = 5
    _wizarr_url: str = ""
    _wizarr_api_key: str = ""
    _wizarr_public_url: str = ""
    _wizarr_server_ids: Tuple[int, ...] = ()
    _wizarr_expires_days: int = 7
    _wizarr_duration: str = "unlimited"
    _emby_register_code: str = ""
    _emby_notify: bool = True
    _emby_notify_openid: str = ""
    _emby_auto_authorize: bool = True
    _welcome_reply: str = ""

    def __init__(self) -> None:
        super().__init__()
        self._init_runtime_state()

    def _init_runtime_state(self) -> None:
        """初始化线程安全的内存状态。"""
        self._lock = threading.RLock()
        self._token_lock = threading.Lock()
        self._seen: "OrderedDict[str, float]" = OrderedDict()
        self._pending: Dict[str, Dict[str, Any]] = {}
        self._last_results: Dict[str, Tuple[float, str]] = {}
        self._emby_auth_pending: Dict[str, float] = {}
        self._emby_auth_failures: Dict[str, List[float]] = {}
        self._running_jobs: Dict[str, int] = {}
        self._emby_linked_openids: Optional[Set[str]] = None
        self._portal_bind_codes: Dict[str, Dict[str, Any]] = {}
        self._portal_login_failures: Dict[str, List[float]] = {}
        self._portal_secret_cache: Optional[str] = None
        self._portal_trending_cache: Dict[
            Tuple[str, int], Tuple[float, List[Dict[str, Any]]]
        ] = {}
        self._access_token: Optional[str] = None
        self._access_token_expire_at: float = 0.0
        self._executor: Optional[ThreadPoolExecutor] = None

    def _ensure_state(self) -> None:
        """兼容测试通过 object.__new__ 构造实例时补齐运行时状态。"""
        if (
            not hasattr(self, "_lock")
            or self._lock is None
            or not hasattr(self, "_token_lock")
            or not hasattr(self, "_emby_auth_pending")
            or not hasattr(self, "_running_jobs")
            or not hasattr(self, "_portal_bind_codes")
            or not hasattr(self, "_portal_login_failures")
        ):
            self._init_runtime_state()

    def init_plugin(self, config: Optional[dict] = None) -> None:
        """读取配置并重建后台任务线程池。"""
        config = config or {}
        self._enabled = bool(config.get("enabled"))
        self._token = str(config.get("token") or "").strip()
        self._appid = str(config.get("appid") or "").strip()
        self._appsecret = str(config.get("appsecret") or "").strip()
        self._mini_appid = str(config.get("mini_appid") or "").strip()
        self._mini_appsecret = str(config.get("mini_appsecret") or "").strip()
        self._wechat_proxy = str(config.get("wechat_proxy") or "").strip()
        use_proxy_value = config.get("wechat_use_system_proxy")
        self._wechat_use_system_proxy = (
            bool(use_proxy_value) if use_proxy_value is not None else False
        )
        self._openids = self._parse_openids(config.get("openids"))
        self._max_results = self._parse_max_results(config.get("max_results"))
        self._wizarr_url = self._strip_url(config.get("wizarr_url"))
        self._wizarr_api_key = str(config.get("wizarr_api_key") or "").strip()
        self._wizarr_public_url = self._strip_url(config.get("wizarr_public_url"))
        self._wizarr_server_ids = tuple(
            self._parse_server_ids(config.get("wizarr_server_ids"))
        )
        self._wizarr_expires_days = self._parse_expires_days(
            config.get("wizarr_expires_days")
        )
        self._wizarr_duration = self._parse_duration(
            config.get("wizarr_duration")
        )
        self._emby_register_code = str(
            config.get("emby_register_code") or ""
        ).strip()
        notify_value = config.get("emby_notify")
        self._emby_notify = bool(notify_value) if notify_value is not None else True
        self._emby_notify_openid = str(
            config.get("emby_notify_openid") or ""
        ).strip()
        auto_value = config.get("emby_auto_authorize")
        self._emby_auto_authorize = bool(auto_value) if auto_value is not None else True
        self._welcome_reply = str(config.get("welcome_reply") or "").strip()
        self._ensure_state()
        self._stop_executor()
        with self._lock:
            self._seen.clear()
            self._pending.clear()
            self._last_results.clear()
            self._emby_auth_pending.clear()
            self._emby_auth_failures.clear()
            self._running_jobs.clear()
            self._portal_bind_codes.clear()
            self._portal_login_failures.clear()
            self._emby_linked_openids = None
        self._portal_secret_cache = None
        with self._token_lock:
            self._access_token = None
            self._access_token_expire_at = 0.0
        if self._enabled:
            self._executor = ThreadPoolExecutor(
                max_workers=4,
                thread_name_prefix="WechatSubscribe",
            )

    def get_state(self) -> bool:
        """插件启用且已配置公众号 Token 时视为可用。"""
        return bool(self._enabled and self._token)

    @staticmethod
    def get_command() -> List[Dict[str, Any]]:
        """当前插件不注册远程命令。"""
        return []

    def stop_service(self) -> None:
        """释放后台任务线程池。"""
        self._stop_executor()

    def get_service(self) -> Optional[List[Dict[str, Any]]]:
        """注册 Emby 新用户注册通知轮询服务。"""
        if not (
            self._enabled
            and self._wizarr_configured()
            and (self._emby_notify or self._emby_auto_authorize)
        ):
            return []
        return [
            {
                "id": f"{self.__class__.__name__}.EmbyRegisterNotify",
                "name": "Emby 注册通知轮询",
                "trigger": IntervalTrigger(seconds=self.EMBY_NOTIFY_INTERVAL),
                "func": self.poll_emby_registrations,
                "kwargs": {},
            }
        ]

    def _stop_executor(self) -> None:
        """安全关闭已有线程池，允许重复调用。"""
        executor = getattr(self, "_executor", None)
        if executor is not None:
            try:
                executor.shutdown(wait=False, cancel_futures=True)
            except TypeError:
                executor.shutdown(wait=False)
        self._executor = None

    def get_form(self) -> Tuple[List[dict], Dict[str, Any]]:
        """返回配置表单与默认配置。"""
        return [
            {
                "component": "VForm",
                "content": [
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 4},
                                "content": [
                                    {
                                        "component": "VSwitch",
                                        "props": {"model": "enabled", "label": "启用插件"},
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 4},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "max_results",
                                            "label": "最多候选数",
                                            "type": "number",
                                            "placeholder": "5",
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12},
                                "content": [
                                    {
                                        "component": "VTextarea",
                                        "props": {
                                            "model": "welcome_reply",
                                            "label": "关注欢迎语（可选）",
                                            "placeholder": "留空则不自动回复关注事件，可使用公众号后台原有的被关注回复",
                                            "rows": 3,
                                            "hint": "填写后，粉丝关注公众号时会自动回复这段文字",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            }
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "token",
                                            "label": "[必填]公众号服务器 Token",
                                            "placeholder": "与微信公众平台服务器配置的 Token 一致",
                                            "hint": "用于校验微信回调签名，需与公众号后台填写的 Token 完全相同",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextarea",
                                        "props": {
                                            "model": "openids",
                                            "label": "[必填]允许的 OpenID",
                                            "placeholder": "多个 OpenID 用换行或逗号分隔",
                                            "rows": 3,
                                            "hint": "名单内的粉丝可以添加订阅；已注册 Emby 并关联有效账号的 OpenID 也会自动允许；不知道自己的 OpenID 时先向公众号发送 /id",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "appid",
                                            "label": "公众号 AppID（可选）",
                                            "placeholder": "异步结果主动推送时填写",
                                            "hint": "与 AppSecret 同时填写后，超过约 4 秒等待的处理结果自动通过客服消息推送（粉丝 48 小时内互动过）；未填写时需粉丝发送「结果」查看；需要测试号或认证服务号",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "appsecret",
                                            "label": "公众号 AppSecret（可选）",
                                            "type": "password",
                                            "placeholder": "异步结果主动推送时填写",
                                            "hint": "与 AppID 同时填写后启用客服消息推送；公众号后台需将 MoviePilot 服务器出口 IP 加入 IP 白名单",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "mini_appid",
                                            "label": "小程序 AppID（可选）",
                                            "hint": "用于微信一键登录，填写小程序的 AppID，不是公众号 AppID",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "mini_appsecret",
                                            "label": "小程序 AppSecret（可选）",
                                            "type": "password",
                                            "hint": "仅在这里填写。与小程序 AppID 一起启用微信登录；留空仍可用绑定码登录",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "wechat_proxy",
                                            "label": "公众号接口代理地址（可选）",
                                            "placeholder": "http://服务器IP:7890 或 socks5h://服务器IP:1080",
                                            "hint": "用于公众号 access_token、客服消息和小程序登录校验；留空直连；使用代理后微信看到的是代理出口 IP，请把该 IP 加入公众号 IP 白名单",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VSwitch",
                                        "props": {
                                            "model": "wechat_use_system_proxy",
                                            "label": "公众号接口使用系统代理",
                                            "hint": "开启且未填写代理地址时，使用 MoviePilot 全局代理访问微信接口",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12},
                                "content": [
                                    {
                                        "component": "VAlert",
                                        "props": {
                                            "type": "info",
                                            "variant": "tonal",
                                            "text": (
                                                "在微信公众平台「设置与开发 → 基本配置 → 服务器配置」中："
                                                "服务器地址填 https://你的MoviePilot域名/api/v1/plugin/"
                                                "WechatSubscribe/callback ，Token 与上方一致，"
                                                "消息加解密方式选择「明文模式」并启用服务器配置。"
                                                "插件最多等待约 4 秒，超时后先回复「收到，正在处理中」并在后台继续执行；"
                                                "未填写 AppID/AppSecret 时需发送「结果」查看，填写后自动通过客服消息推送"
                                                "（粉丝 48 小时内互动过）。"
                                            ),
                                        },
                                    }
                                ],
                            }
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "wizarr_url",
                                            "label": "Wizarr 地址（Emby 注册可选）",
                                            "placeholder": "http://wizarr:5690",
                                            "hint": "MoviePilot 能访问到的 Wizarr 地址，末尾不需要加 /api",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "wizarr_api_key",
                                            "label": "Wizarr API Key",
                                            "type": "password",
                                            "placeholder": "在 Wizarr 设置 → API Keys 创建",
                                            "hint": "用于调用 Wizarr 创建 Emby 注册邀请",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "wizarr_public_url",
                                            "label": "Wizarr 对外注册地址（可选）",
                                            "placeholder": "https://join.example.com",
                                            "hint": "公众号粉丝打开链接时使用的地址；留空则使用上面的 Wizarr 地址",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "wizarr_server_ids",
                                            "label": "Wizarr Emby 服务器 ID（可选）",
                                            "placeholder": "多个用逗号分隔；留空自动选择第一个已验证的 Emby 服务器",
                                            "hint": "Wizarr 有多个 Emby 服务器时填写，可在 Wizarr 服务器列表或 /api/servers 中查看",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "wizarr_expires_days",
                                            "label": "注册链接有效期（天）",
                                            "type": "number",
                                            "placeholder": "7",
                                            "hint": "支持 1、7、30 天，默认 7 天",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "wizarr_duration",
                                            "label": "Emby 账号有效期",
                                            "placeholder": "unlimited",
                                            "hint": "填 unlimited 表示长期有效，或填天数如 30",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "emby_register_code",
                                            "label": "[必填]Emby 注册认证码",
                                            "type": "password",
                                            "placeholder": "粉丝必须先输入该认证码才能获取注册链接",
                                            "hint": "留空则禁用 Emby 注册；粉丝发送 /emby 后需回复该认证码，也可直接发送 /emby 认证码",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            },
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VSwitch",
                                        "props": {
                                            "model": "emby_notify",
                                            "label": "有人注册 Emby 时通知我",
                                        },
                                    }
                                ],
                            },
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 6},
                                "content": [
                                    {
                                        "component": "VSwitch",
                                        "props": {
                                            "model": "emby_auto_authorize",
                                            "label": "已注册 Emby 用户自动允许订阅",
                                            "hint": "通过公众号 /emby 邀请链接完成注册后，自动关联 OpenID 与 Emby 账号并允许订阅，无需手动加入白名单；Emby 账号被删除后自动收回",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            }
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "emby_notify_openid",
                                            "label": "接收注册通知的公众号 OpenID（可选）",
                                            "placeholder": "例如自己的 OpenID，可向公众号发送 /id 获取",
                                            "hint": "填写后额外用客服消息通知该 OpenID（需配置 AppID/AppSecret，且该 OpenID 48 小时内与公众号互动过）；留空只走 MoviePilot 通知渠道",
                                            "persistent-hint": True,
                                        },
                                    }
                                ],
                            }
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12},
                                "content": [
                                    {
                                        "component": "VAlert",
                                        "props": {
                                            "type": "info",
                                            "variant": "tonal",
                                            "text": (
                                                "配置 Wizarr 与 Emby 注册认证码后，任何关注者发送 /emby 并输入认证码"
                                                "即可获得一条限 1 人使用的注册链接。开启「已注册 Emby 用户自动允许订阅」后，"
                                                "通过公众号邀请链接完成的注册会把申请人的 OpenID 与 Emby 账号自动关联，"
                                                "关联有效期间自动允许其搜索和添加订阅（无需再手动加白名单）；Emby 账号被删除后\n"
                                                "自动收回。Wizarr 地址填 MoviePilot 可访问的容器/内网地址，对外注册地址填"
                                                "粉丝可打开的域名；不填服务器 ID 时自动选择第一个已验证 Emby 服务器。"
                                            ),
                                        },
                                    }
                                ],
                            }
                        ],
                    },
                    {
                        "component": "VRow",
                        "content": [
                            {
                                "component": "VCol",
                                "props": {"cols": 12, "md": 4},
                                "content": [
                                    {
                                        "component": "VBtn",
                                        "props": {
                                            "color": "primary",
                                            "variant": "tonal",
                                            "prepend-icon": "mdi-bell-ring-outline",
                                        },
                                        "text": "发送测试通知（需先保存配置）",
                                        "events": {
                                            "click": {
                                                "api": f"plugin/{self.__class__.__name__}/notify/test",
                                                "method": "post",
                                                "params": {},
                                            }
                                        },
                                    }
                                ],
                            }
                        ],
                    },
                ],
            }
        ], {
            "enabled": False,
            "token": "",
            "openids": "",
            "appid": "",
            "appsecret": "",
            "mini_appid": "",
            "mini_appsecret": "",
            "wechat_proxy": "",
            "wechat_use_system_proxy": False,
            "max_results": 5,
            "wizarr_url": "",
            "wizarr_api_key": "",
            "wizarr_public_url": "",
            "wizarr_server_ids": "",
            "wizarr_expires_days": 7,
            "wizarr_duration": "unlimited",
            "emby_register_code": "",
            "emby_notify": True,
            "emby_notify_openid": "",
            "emby_auto_authorize": True,
            "welcome_reply": "",
        }

    def get_page(self) -> Optional[List[Dict[str, Any]]]:
        """返回插件详情页中的公众号配置与使用说明。"""
        return [
            {
                "component": "VAlert",
                "props": {
                    "type": "info",
                    "variant": "tonal",
                    "text": (
                        "公众号服务器地址填 https://你的MoviePilot地址/api/v1/plugin/"
                        "WechatSubscribe/callback，消息加解密方式选「明文模式」。"
                        "向公众号发送「搜 片名」即可搜索并添加订阅；发送 /emby 并输入认证码获取 Emby 注册链接，"
                        "注册成功后会自动关联 OpenID 并允许订阅；发送「绑定」获取 Emby 门户登录绑定码；"
                        "发送 /id 查看 OpenID，发送「帮助」查看用法。"
                    ),
                },
            },
            {
                "component": "VRow",
                "content": [
                    {
                        "component": "VCol",
                        "props": {"cols": 12, "md": 4},
                        "content": [
                            {
                                "component": "VBtn",
                                "props": {
                                    "color": "primary",
                                    "variant": "tonal",
                                    "block": True,
                                    "prepend-icon": "mdi-bell-ring-outline",
                                },
                                "text": "发送测试通知",
                                "events": {
                                    "click": {
                                        "api": f"plugin/{self.__class__.__name__}/notify/test",
                                        "method": "post",
                                        "params": {},
                                    }
                                },
                            }
                        ],
                    }
                ],
            },
        ]

    def get_api(self) -> List[Dict[str, Any]]:
        """注册公众号服务器回调接口，端点内自行校验公众号 Token 签名。"""
        return [
            {
                "path": "/callback",
                "endpoint": self.api_callback,
                "methods": ["GET", "POST"],
                "allow_anonymous": True,
                "summary": "微信公众号消息回调",
                "description": (
                    "供微信公众号服务器配置验证与消息接收。请求按插件中配置的 Token "
                    "校验签名，并按 OpenID 白名单或已关联的有效 Emby 账号控制订阅权限。"
                ),
                "response_class": Response,
                "response_model": None,
                "responses": {
                    200: {
                        "content": {
                            "text/plain": {"schema": {"type": "string"}},
                            "application/xml": {"schema": {"type": "string"}},
                        }
                    },
                    403: {"description": "签名校验失败"},
                },
            },
            {
                "path": "/notify/test",
                "endpoint": self.api_notify_test,
                "methods": ["POST"],
                "auth": "bear",
                "summary": "发送测试通知",
                "description": "向管理员发送一条测试通知，检查公众号客服消息与 MoviePilot 插件通知渠道",
            },
            self._portal_api("/portal/api/login", "POST", self.api_portal_login, "门户绑定码登录"),
            self._portal_api("/portal/api/wechat/login", "POST", self.api_portal_wechat_login, "小程序微信登录与首次关联"),
            self._portal_api("/portal/api/wechat/unlink", "POST", self.api_portal_wechat_unlink, "解除小程序微信关联"),
            self._portal_api("/portal/api/logout", "POST", self.api_portal_logout, "门户退出登录"),
            self._portal_api("/portal/api/me", "GET", self.api_portal_me, "门户当前登录用户"),
            self._portal_api("/portal/api/subscriptions", "GET", self.api_portal_subscriptions, "门户订阅列表"),
            self._portal_api("/portal/api/media/trending", "GET", self.api_portal_media_trending, "门户热门影视"),
            self._portal_api("/portal/api/media/search", "POST", self.api_portal_media_search, "门户媒体搜索"),
            self._portal_api("/portal/api/media/subscribe", "POST", self.api_portal_media_subscribe, "门户添加订阅"),
            self._portal_api("/portal/api/emby/libraries", "GET", self.api_portal_emby_libraries, "门户 Emby 媒体库"),
            self._portal_api("/portal/api/emby/latest", "GET", self.api_portal_emby_latest, "门户 Emby 最近入库"),
            self._portal_api("/portal/api/emby/items", "GET", self.api_portal_emby_items, "门户 Emby 媒体库条目"),
            self._portal_api("/portal/api/emby/search", "GET", self.api_portal_emby_search, "门户 Emby 库内搜索"),
            {
                "path": "/portal/image",
                "endpoint": self.api_portal_image,
                "methods": ["GET"],
                "allow_anonymous": True,
                "summary": "门户图片代理",
                "description": "按门户返回的签名地址代理 Emby 与订阅海报图片",
                "response_class": Response,
                "response_model": None,
                "responses": {
                    200: {"content": {"image/*": {"schema": {"type": "string", "format": "binary"}}}},
                    403: {"description": "签名无效"},
                },
            },
        ]

    @staticmethod
    def _portal_api(
        path: str,
        method: str,
        endpoint: Any,
        summary: str,
    ) -> Dict[str, Any]:
        """构造面向 Emby 门户的匿名 API 路由描述，端点自行校验门户 Token。"""
        return {
            "path": path,
            "endpoint": endpoint,
            "methods": [method],
            "allow_anonymous": True,
            "summary": summary,
            "description": f"{summary}；接口内校验门户会话 Token，不接受 MoviePilot API Token。",
            "response_class": Response,
            "response_model": None,
        }

    def api_notify_test(self) -> Dict[str, Any]:
        """向管理员发送测试通知，分别报告公众号客服消息与 MP 通知结果。"""
        if not self._enabled:
            return {"success": False, "message": "插件未启用，请先保存并启用插件"}
        title = "公众号订阅测试通知"
        text = "这是一条来自「公众号订阅」插件的测试通知，收到说明通知渠道配置正常。"
        parts: List[str] = []
        mp_ok = True
        try:
            self.post_message(mtype=MessageType.Plugin, title=title, text=text)
            parts.append("MoviePilot 插件通知已发送")
        except Exception as err:
            mp_ok = False
            logger.warning(f"发送 MoviePilot 测试通知失败：{err}")
            parts.append(f"MoviePilot 插件通知发送失败：{err}")
        target = (self._emby_notify_openid or "").strip()
        wechat_ok = False
        if not target:
            parts.append("公众号客服消息未发送：未配置「接收注册通知的公众号 OpenID」")
        elif not self._can_push():
            parts.append("公众号客服消息未发送：未配置公众号 AppID/AppSecret")
        else:
            try:
                wechat_ok = self._send_custom_message(target, f"{title}\n{text}")
            except Exception as err:
                logger.warning(f"发送公众号测试通知失败：{err}")
                wechat_ok = False
            if wechat_ok:
                self._remember_result(target, f"{title}\n{text}")
                parts.append(f"公众号客服消息已发送给 {target}")
            else:
                parts.append(
                    "公众号客服消息发送失败，请查看日志中的 errcode"
                    "（40164 IP 白名单、45015 48 小时互动窗口、"
                    "48001 公众号无客服消息接口权限，需认证服务号或测试号；AppID/AppSecret 错误）"
                )
        success = wechat_ok if target else False
        if target and wechat_ok and not mp_ok:
            success = True
        message = "；".join(parts)
        logger.info(f"测试通知结果：{message}")
        return {"success": bool(success), "message": message}

    async def api_callback(self, request: Request) -> Response:
        """处理微信公众号服务器验证（GET）与用户消息（POST）。"""
        self._ensure_state()
        params = request.query_params
        signature = params.get("signature", "")
        timestamp = params.get("timestamp", "")
        nonce = params.get("nonce", "")
        method = (request.method or "").upper()

        if method == "GET":
            if not self._enabled or not self._token:
                return self._plain("plugin disabled", status_code=503)
            if not verify_signature(self._token, signature, timestamp, nonce):
                return self._plain("invalid signature", status_code=403)
            return self._plain(params.get("echostr", ""))

        if method != "POST":
            return self._plain("method not allowed", status_code=405)
        if not self._enabled:
            return self._plain("plugin disabled", status_code=503)
        if not self._token:
            return self._plain("token not configured", status_code=403)
        if not verify_signature(self._token, signature, timestamp, nonce):
            logger.warning("公众号回调验签失败，请检查插件 Token 与公众号服务器配置是否一致")
            return self._plain("invalid signature", status_code=403)

        try:
            raw = await request.body()
        except Exception as err:
            logger.warning(f"读取公众号回调报文失败：{err}")
            return self._plain("bad request", status_code=400)
        if len(raw) > MAX_XML_BYTES:
            return self._plain("payload too large", status_code=413)
        try:
            message = parse_message_xml(raw)
        except ValueError as err:
            logger.warning(f"公众号回调报文解析失败：{err}")
            return self._plain("bad request", status_code=400)
        if not message.get("FromUserName") or not message.get("ToUserName"):
            return self._plain("bad request", status_code=400)

        try:
            dispatched = self._dispatch_message(message)
        except Exception as err:
            logger.error(f"公众号消息处理异常：{err}")
            return self._xml_reply(
                message.get("ToUserName", ""),
                message.get("FromUserName", ""),
                "处理失败，请稍后重试。",
            )

        if dispatched.get("silent"):
            return self._plain("success")

        official = message.get("ToUserName", "")
        openid = message.get("FromUserName", "")
        if "reply" in dispatched:
            return self._xml_reply(official, openid, str(dispatched["reply"]))

        job = dispatched.get("job")
        if job is None:
            return self._xml_reply(official, openid, "暂不支持该消息。")
        future = self._submit_job(job)
        if future is None:
            return self._xml_reply(official, openid, "后台任务繁忙，请稍后重试。")
        return await self._wait_for_job(future, openid, official)

    @staticmethod
    def _plain(text: str, status_code: int = 200) -> Response:
        """返回纯文本响应。"""
        return Response(content=text, media_type="text/plain", status_code=status_code)

    @classmethod
    def _xml_reply(cls, official: str, openid: str, content: str) -> Response:
        """构造并返回被动回复 XML。"""
        xml = build_text_reply(
            to_openid=openid,
            from_official=official,
            content=truncate_utf8(content, cls.REPLY_MAX_BYTES),
        )
        return Response(content=xml, media_type="application/xml")

    def _submit_job(self, job: Any) -> Optional[Future]:
        """提交后台任务；插件未启用或线程池不可用时返回 None。"""
        self._ensure_state()
        executor = getattr(self, "_executor", None)
        if executor is None:
            return None
        try:
            return executor.submit(job)
        except RuntimeError:
            return None

    async def _wait_for_job(self, future: Future, openid: str, official: str) -> Response:
        """短暂等待同步结果；超时后转后台并在需要时通过客服消息推送。"""
        state_lock = threading.Lock()
        state: Dict[str, Any] = {
            "mode": "pending",
            "result": None,
            "delivered": False,
        }
        self._mark_job_started(openid)

        def on_done(fut: Future) -> None:
            """任务完成时记录结果，并在超时路径认领推送职责。"""
            try:
                try:
                    result = str(fut.result() or "")
                except Exception as err:
                    logger.error(f"公众号订阅后台任务异常：{err}")
                    result = "处理失败，请稍后重试。"
                if result:
                    self._remember_result(openid, result)
                deliver: Optional[str] = None
                with state_lock:
                    state["result"] = result
                    if state["mode"] == "async" and not state["delivered"]:
                        state["delivered"] = True
                        deliver = result or None
                if deliver is not None:
                    self._deliver_result(openid, deliver)
            finally:
                self._mark_job_finished(openid)

        future.add_done_callback(on_done)
        try:
            result = await asyncio.wait_for(
                asyncio.shield(asyncio.wrap_future(future)),
                timeout=self.SYNC_REPLY_TIMEOUT,
            )
        except asyncio.TimeoutError:
            deliver: Optional[str] = None
            with state_lock:
                state["mode"] = "async"
                if state["result"] is not None and not state["delivered"]:
                    state["delivered"] = True
                    deliver = state["result"] or None
            if deliver is not None:
                threading.Thread(
                    target=self._deliver_result,
                    args=(openid, deliver),
                    daemon=True,
                ).start()
            ack = "收到，正在处理中。"
            if self._can_push():
                ack += "处理完成后会通过公众号消息发给你。"
            else:
                ack += "完成后发送「结果」查看。"
            return self._xml_reply(official, openid, ack)
        except Exception as err:
            logger.error(f"公众号订阅任务执行失败：{err}")
            with state_lock:
                state["mode"] = "passive"
            return self._xml_reply(official, openid, "处理失败，请稍后重试。")

        with state_lock:
            state["mode"] = "passive"
        text = str(result or "")
        if not text:
            return self._plain("success")
        self._remember_result(openid, text)
        return self._xml_reply(official, openid, text)

    def _dispatch_message(self, message: Dict[str, str]) -> Dict[str, Any]:
        """解析入站消息，返回即时回复或待执行的后台任务。"""
        self._ensure_state()
        openid = (message.get("FromUserName") or "").strip()
        if not openid:
            return {"silent": True}

        msg_type = (message.get("MsgType") or "").strip().lower()
        dedup_key = (message.get("MsgId") or "").strip()
        if not dedup_key:
            dedup_key = "|".join([
                openid,
                message.get("CreateTime", ""),
                msg_type,
                message.get("Event", ""),
                message.get("EventKey", ""),
                message.get("Content", ""),
            ])
        if self._is_duplicate(dedup_key):
            return {"silent": True}

        if msg_type == "event":
            event = (message.get("Event") or "").strip().lower()
            if event == "click":
                return self._handle_menu_click(
                    openid, (message.get("EventKey") or "").strip()
                )
            if event == "subscribe":
                welcome = getattr(self, "_welcome_reply", "") or ""
                if welcome:
                    return {"reply": welcome}
                return {"silent": True}
            return {"silent": True}
        if msg_type != "text":
            return {"reply": "目前只支持发送文字消息，请直接发送片名。"}

        content = (message.get("Content") or "").strip()
        normalized = content.lower()

        if normalized in {"id", "/id", "我的id", "我的openid", "openid"}:
            return {"reply": f"你的 OpenID：{openid}"}

        if not content:
            return {"reply": self._help_text()}
        if normalized in {"help", "/help", "帮助", "?", "？", "菜单"}:
            return {"reply": self._help_text()}
        if normalized in {"result", "/result", "结果", "/结果", "查看结果"}:
            result = self._get_last_result(openid)
            if result:
                return {"reply": result}
            if self._has_running_job(openid):
                return {"reply": "还在处理中，请稍等几秒再发送「结果」查看。"}
            return {"reply": "暂无处理结果，请发送「搜 片名」，例如：搜 三体"}

        if normalized in {"cancel", "/cancel", "取消"}:
            with self._lock:
                self._pending.pop(openid, None)
                self._emby_auth_pending.pop(openid, None)
            return {"reply": "已取消当前操作，请发送「搜 片名」或 /emby。"}

        if normalized in {"bind", "/bind", "绑定", "/绑定", "绑定码", "/绑定码", "登录", "/登录"}:
            return self._handle_portal_bind_command(openid)

        if normalized in {"解绑小程序", "/解绑小程序"}:
            with self._lock:
                if not self._portal_identity(openid):
                    return {"silent": True}
                return {"reply": self._unlink_mini(openid)}

        # Emby 注册对所有关注者开放（由注册认证码把关），不要求先进入订阅白名单
        emby_code = parse_emby_command(content)
        if emby_code is not None:
            return self._handle_emby_command(openid, emby_code.strip())

        if self._has_pending_emby_auth(openid):
            if content.startswith("/"):
                self._clear_emby_auth(openid)
            else:
                ok, error_message = self._verify_emby_code(openid, content)
                if ok:
                    return {"job": lambda: self._register_emby(openid)}
                return {"reply": error_message}

        selection = parse_selection(content)
        search = parse_search_command(content)

        if not self._is_allowed(openid):
            logger.warning(f"公众号订阅忽略未授权 OpenID：{openid}")
            if (
                search is not None
                and self._emby_auto_authorize
                and self._wizarr_configured()
            ):
                title, season = search
                return {
                    "job": lambda title=title, season=season: self._sync_links_and_search(
                        openid, title, season
                    )
                }
            return {"silent": True}

        if content.startswith("/"):
            return {"reply": "未知命令，发送「帮助」查看用法。"}

        if selection is None and search is None:
            if content.startswith(("搜", "搜索")):
                return {"reply": "请发送：搜 片名，例如：搜 三体"}
            return {
                "reply": "未识别命令。发送「搜 片名」搜索，例如：搜 三体；发送「帮助」查看用法。"
            }

        pending = self._get_pending(openid)
        if selection is not None:
            if pending is None:
                return {"reply": "当前没有待选择的搜索结果，请发送「搜 片名」重新搜索。"}
            index, season_override = selection
            candidates = pending["candidates"]
            if index < 1 or index > len(candidates):
                return {"reply": f"编号超出范围，请回复 1-{len(candidates)}。"}
            candidate = candidates[index - 1]
            season = season_override if season_override is not None else pending.get("season")
            if not self._is_tv(candidate):
                season = None
            with self._lock:
                self._pending.pop(openid, None)
            return {
                "job": lambda candidate=candidate, season=season: self._add_subscription(
                    candidate, season
                )
            }

        if search is None:
            return {"reply": "请发送：搜 片名，例如：搜 三体"}
        title, season = search
        with self._lock:
            self._pending.pop(openid, None)
        return {
            "job": lambda title=title, season=season: self._search_and_subscribe(
                openid, title, season
            )
        }

    def _handle_emby_command(self, openid: str, supplied_code: str) -> Dict[str, Any]:
        """处理 /emby 文本指令或菜单点击，返回认证提示或注册后台任务。"""
        if not self._wizarr_configured():
            return {
                "reply": (
                    "Emby 注册服务尚未配置，请联系管理员在「公众号订阅」插件中"
                    "填写 Wizarr 地址和 API Key。"
                )
            }
        if not self._emby_register_code:
            return {
                "reply": (
                    "Emby 注册尚未配置认证码，请联系管理员在插件中设置"
                    "「Emby 注册认证码」。"
                )
            }
        code = str(supplied_code or "").strip()
        if code:
            ok, error_message = self._verify_emby_code(openid, code)
            if not ok:
                return {"reply": error_message}
            return {"job": lambda: self._register_emby(openid)}
        self._start_emby_auth(openid)
        return {
            "reply": (
                "请回复 Emby 注册认证码完成验证。\n"
                "也可以直接发送：/emby 认证码，或发送「取消」退出。"
            )
        }

    def _handle_menu_click(self, openid: str, event_key: str) -> Dict[str, Any]:
        """处理公众号自定义菜单 CLICK 事件。"""
        key = str(event_key or "").strip().upper()
        if key == "WX_SEARCH":
            if not self._is_allowed(openid):
                logger.warning(f"公众号订阅忽略未授权菜单点击：{openid}")
                return {"silent": True}
            return {
                "reply": "请发送：搜 片名\n例如：搜 三体、搜 三体 第二季"
            }
        if key == "WX_EMBY":
            return self._handle_emby_command(openid, "")
        if key == "WX_ID":
            return {"reply": f"你的 OpenID：{openid}"}
        if key in {"WX_HELP", "WX_MENU"}:
            return {"reply": self._help_text()}
        return {"silent": True}

    def _sync_links_and_search(
        self, openid: str, title: str, season: Optional[int]
    ) -> str:
        """未授权用户先同步一次 Wizarr 关联，关联成功则继续搜索订阅。"""
        if self._emby_auto_authorize and self._wizarr_configured():
            self.poll_emby_registrations()
        if not self._is_allowed(openid):
            # 仍未授权：不返回任何内容，由回调返回 success 静默忽略
            return ""
        return self._search_and_subscribe(openid, title, season)

    def _search_and_subscribe(
        self, openid: str, title: str, season: Optional[int]
    ) -> str:
        """搜索片名；唯一结果直接订阅，多个结果登记候选等待编号选择。"""
        candidates = self._search_candidates(title)
        if not candidates:
            return f"没有找到《{title}》相关的影视信息，请尝试完整片名或英文名。"
        if len(candidates) == 1:
            return self._add_subscription(candidates[0], season)
        with self._lock:
            self._pending[openid] = {
                "time": time.time(),
                "candidates": candidates,
                "season": season,
            }
        return self._format_candidates(candidates, season)

    def _search_candidates(self, title: str) -> List[Dict[str, Any]]:
        """调用 MoviePilot 媒体链搜索并转换为精简候选。"""
        try:
            meta = MetaInfo(title=title)
        except Exception as err:
            logger.error(f"公众号搜索构造元数据失败：{title} {err}")
            return []
        chain = MediaChain()
        medias: List[Any] = []
        for source in self.SEARCH_SOURCES:
            try:
                found = chain.search_medias(meta=meta, media_source=source) or []
            except Exception as err:
                logger.warning(f"公众号搜索 {source.value} 失败：{title} {err}")
                found = []
            if found:
                medias = list(found)
                break
        candidates: List[Dict[str, Any]] = []
        seen = set()
        for media in medias:
            candidate = self._candidate_from_media(media)
            if candidate is None:
                continue
            key = (candidate["media_source"], candidate["media_id"])
            if key in seen:
                continue
            seen.add(key)
            candidates.append(candidate)
            if len(candidates) >= self._max_results:
                break
        return candidates

    def _candidate_from_media(self, media: Any) -> Optional[Dict[str, Any]]:
        """从宿主 MediaInfo 提取订阅所需的稳定身份与展示字段。"""
        title = str(getattr(media, "title", "") or "").strip()
        media_id = str(getattr(media, "media_id", "") or "").strip()
        source = self._media_source(getattr(media, "media_source", None))
        if not title or not media_id or source is None:
            return None
        mtype = self._media_type(getattr(media, "type", None)) or MediaType.UNKNOWN
        number_of_seasons = getattr(media, "number_of_seasons", None)
        seasons = getattr(media, "seasons", None)
        if not number_of_seasons and isinstance(seasons, dict) and seasons:
            number_of_seasons = len(seasons)
        try:
            number_of_seasons = int(number_of_seasons) if number_of_seasons else None
        except (TypeError, ValueError):
            number_of_seasons = None
        poster = str(getattr(media, "poster_path", "") or "").strip()
        if poster:
            poster = poster.replace("original", "w500")
        backdrop = str(getattr(media, "backdrop_path", "") or "").strip()
        if backdrop:
            backdrop = backdrop.replace("original", "w1280")
        try:
            vote = getattr(media, "vote_average", None)
            vote = float(vote) if vote is not None else None
        except (TypeError, ValueError):
            vote = None
        return {
            "title": title,
            "year": str(getattr(media, "year", "") or "").strip(),
            "type": mtype,
            "media_source": source,
            "media_id": media_id,
            "number_of_seasons": number_of_seasons,
            "poster": poster or None,
            "backdrop": backdrop or None,
            "overview": str(getattr(media, "overview", "") or "").strip(),
            "vote": vote,
        }

    def _add_subscription(
        self, candidate: Dict[str, Any], season: Optional[int]
    ) -> str:
        """调用宿主订阅链添加单个候选。"""
        mtype = self._media_type(candidate.get("type"))
        source = self._media_source(candidate.get("media_source"))
        title = str(candidate.get("title") or "").strip()
        media_id = str(candidate.get("media_id") or "").strip()
        year = str(candidate.get("year") or "").strip()
        if not title or not media_id or source is None or mtype is None:
            return "候选信息不完整，无法添加订阅。"

        effective_season: Optional[int] = None
        if mtype == MediaType.TV:
            effective_season = season if isinstance(season, int) and season > 0 else 1
            if effective_season > 99:
                return "季号超出范围，请使用 1-99 之间的季数。"

        add_args: Dict[str, Any] = {
            "title": title,
            "year": year,
            "mtype": mtype,
            "media_source": source,
            "media_id": media_id,
            "exist_ok": True,
            "username": self.USERNAME,
        }
        if effective_season is not None:
            add_args["season"] = effective_season

        try:
            sid, msg = SubscribeChain().add(**add_args)
        except Exception as err:
            logger.error(f"公众号添加订阅异常：{title} {err}")
            return f"添加订阅失败：{title}（{err}）"
        label = self._format_result_label(candidate, effective_season)
        if not sid:
            reason = str(msg or "未知原因")
            return f"添加订阅失败：{label}（{reason}）"
        if msg and "存在" in str(msg):
            return f"订阅已存在：{label}"
        return f"已添加订阅：{label}"

    def _format_candidates(
        self, candidates: List[Dict[str, Any]], season: Optional[int]
    ) -> str:
        """构造候选编号列表回复。"""
        lines = [f"找到 {len(candidates)} 个结果，回复编号添加订阅："]
        for idx, candidate in enumerate(candidates, 1):
            label = self._format_candidate_label(candidate)
            hint = ""
            if self._is_tv(candidate):
                total = candidate.get("number_of_seasons")
                if isinstance(total, int) and total > 1:
                    hint = f" 共{total}季"
            lines.append(f"{idx}. {label}{hint}")
        if season:
            lines.append(f"当前指定第 {season} 季；回复「1」使用该季，或「1 2」指定第 2 季。")
        else:
            lines.append("剧集可回复如「1 2」指定第 2 季，不指定默认第 1 季。")
        lines.append("取消请回复「取消」。")
        return "\n".join(lines)

    def _format_candidate_label(self, candidate: Dict[str, Any]) -> str:
        """格式化候选标题、年份与类型。"""
        title = str(candidate.get("title") or "").strip()
        year = str(candidate.get("year") or "").strip()
        mtype = self._media_type(candidate.get("type"))
        type_label = mtype.value if mtype is not None else "未知"
        year_text = f" ({year})" if year else ""
        return f"{title}{year_text} [{type_label}]"

    def _format_result_label(
        self, candidate: Dict[str, Any], season: Optional[int]
    ) -> str:
        """格式化订阅结果中的媒体名称与季数。"""
        title = str(candidate.get("title") or "").strip()
        year = str(candidate.get("year") or "").strip()
        year_text = f" ({year})" if year else ""
        season_text = f" 第 {season} 季" if season else ""
        return f"{title}{year_text}{season_text}"

    def _is_tv(self, candidate: Dict[str, Any]) -> bool:
        """判断候选是否为电视剧。"""
        return self._media_type(candidate.get("type")) == MediaType.TV

    @staticmethod
    def _media_type(value: Any) -> Optional[MediaType]:
        """将枚举或字符串规范化为 MediaType。"""
        if isinstance(value, MediaType):
            return value
        if value is None:
            return None
        try:
            return MediaType(value)
        except (TypeError, ValueError):
            return None

    @staticmethod
    def _media_source(value: Any) -> Optional[MediaSource]:
        """将枚举或字符串规范化为 MediaSource。"""
        if isinstance(value, MediaSource):
            return value
        if value is None:
            return None
        try:
            return MediaSource(value)
        except (TypeError, ValueError):
            return None

    def _is_allowed(self, openid: str) -> bool:
        """白名单内或已关联有效 Emby 账号的 OpenID 允许订阅。"""
        if not openid:
            return False
        if openid in self._openids:
            return True
        if not self._emby_auto_authorize:
            return False
        return openid in self._load_linked_openids()

    def _load_linked_openids(self) -> Set[str]:
        """加载持久化保存的 OpenID → Emby 账号关联。"""
        self._ensure_state()
        with self._lock:
            cached = getattr(self, "_emby_linked_openids", None)
            if cached is not None:
                return set(cached)
        try:
            identities = self.get_data("emby_identities")
        except Exception as err:
            logger.warning(f"读取 Emby 账号关联数据失败：{err}")
            identities = None
        linked: Set[str] = set()
        if isinstance(identities, dict):
            for openid, entry in identities.items():
                if openid and isinstance(entry, dict) and entry.get("username"):
                    linked.add(str(openid))
        with self._lock:
            self._emby_linked_openids = linked
        return set(linked)

    @staticmethod
    def _denied_text(openid: str) -> str:
        """未授权用户的简短引导文案。"""
        return (
            "你还没有订阅权限。\n"
            f"OpenID：{openid}\n"
            "请发送 /emby 注册 Emby，或联系管理员加入白名单。"
        )

    def _is_duplicate(self, key: str) -> bool:
        """按消息标识去重，避免微信重试导致重复处理。"""
        now = time.time()
        with self._lock:
            while self._seen:
                first_key, first_ts = next(iter(self._seen.items()))
                if now - first_ts <= self.SEEN_TTL and len(self._seen) <= 512:
                    break
                self._seen.popitem(last=False)
            if key in self._seen and now - self._seen[key] <= self.SEEN_TTL:
                return True
            self._seen[key] = now
            return False

    def _get_pending(self, openid: str) -> Optional[Dict[str, Any]]:
        """读取未过期的候选选择状态。"""
        now = time.time()
        with self._lock:
            entry = self._pending.get(openid)
            if not entry:
                return None
            if now - float(entry.get("time") or 0) > self.PENDING_TTL:
                self._pending.pop(openid, None)
                return None
            return entry

    def _mark_job_started(self, openid: str) -> None:
        """记录该 OpenID 当前有后台任务在执行。"""
        with self._lock:
            self._running_jobs[openid] = self._running_jobs.get(openid, 0) + 1

    def _mark_job_finished(self, openid: str) -> None:
        """后台任务结束后递减计数。"""
        with self._lock:
            count = self._running_jobs.get(openid, 0)
            if count <= 1:
                self._running_jobs.pop(openid, None)
            else:
                self._running_jobs[openid] = count - 1

    def _has_running_job(self, openid: str) -> bool:
        """判断该 OpenID 是否有未完成的后台任务。"""
        with self._lock:
            return self._running_jobs.get(openid, 0) > 0

    def _remember_result(self, openid: str, text: str) -> None:
        """记录最近一次处理结果供「结果」指令查询。"""
        with self._lock:
            self._last_results[openid] = (time.time(), str(text or ""))

    def _get_last_result(self, openid: str) -> Optional[str]:
        """读取未过期的最近一次处理结果。"""
        with self._lock:
            item = self._last_results.get(openid)
            if not item:
                return None
            timestamp, text = item
            if time.time() - timestamp > self.LAST_RESULT_TTL:
                self._last_results.pop(openid, None)
                return None
            return text

    @staticmethod
    def _parse_openids(value: Any) -> Set[str]:
        """解析 OpenID 白名单，支持换行、逗号或分号分隔。"""
        if isinstance(value, (list, tuple, set)):
            raw = " ".join(str(item) for item in value)
        else:
            raw = str(value or "")
        return {
            item.strip()
            for item in re.split(r"[\s,;，；]+", raw)
            if item.strip()
        }

    @staticmethod
    def _parse_max_results(value: Any) -> int:
        """解析候选数量上限，默认 5，限制在 1-10。"""
        if value is None or isinstance(value, bool) or str(value).strip() == "":
            return 5
        try:
            number = int(value)
        except (TypeError, ValueError):
            return 5
        return max(1, min(10, number))

    @staticmethod
    def _strip_url(value: Any) -> str:
        """规范化服务地址，去掉首尾空白与末尾斜杠。"""
        return str(value or "").strip().rstrip("/")

    @staticmethod
    def _parse_server_ids(value: Any) -> List[int]:
        """解析 Wizarr 服务器 ID 列表，支持逗号或空白分隔。"""
        raw = str(value or "").strip()
        if not raw:
            return []
        result: List[int] = []
        for item in re.split(r"[\s,;，；]+", raw):
            text = item.strip()
            if not text.isdigit():
                continue
            server_id = int(text)
            if server_id > 0 and server_id not in result:
                result.append(server_id)
        return result

    @staticmethod
    def _parse_expires_days(value: Any) -> int:
        """解析注册链接有效期，Wizarr 仅支持 1/7/30 天。"""
        if value is None or isinstance(value, bool):
            return 7
        try:
            days = int(value)
        except (TypeError, ValueError):
            return 7
        return days if days in (1, 7, 30) else 7

    @staticmethod
    def _parse_duration(value: Any) -> str:
        """解析 Emby 账号有效期：unlimited 或正整数天数。"""
        text = str(value or "").strip().lower()
        if not text or text == "unlimited":
            return "unlimited"
        if text.isdigit() and int(text) > 0:
            return text
        return "unlimited"

    def _start_emby_auth(self, openid: str) -> None:
        """登记该 OpenID 等待输入 Emby 注册认证码。"""
        with self._lock:
            self._emby_auth_pending[openid] = time.time()
            self._pending.pop(openid, None)

    def _has_pending_emby_auth(self, openid: str) -> bool:
        """判断 OpenID 是否处于未过期的认证码等待状态。"""
        now = time.time()
        with self._lock:
            started = self._emby_auth_pending.get(openid)
            if started is None:
                return False
            if now - started > self.EMBY_AUTH_TTL:
                self._emby_auth_pending.pop(openid, None)
                return False
            return True

    def _clear_emby_auth(self, openid: str) -> None:
        """清除该 OpenID 的认证码等待状态。"""
        with self._lock:
            self._emby_auth_pending.pop(openid, None)

    def _verify_emby_code(self, openid: str, supplied: str) -> Tuple[bool, str]:
        """校验 Emby 注册认证码，并限制暴力尝试次数。"""
        if not self._emby_register_code:
            return False, "Emby 注册尚未配置认证码，请联系管理员。"
        now = time.time()
        with self._lock:
            failures = [
                ts
                for ts in self._emby_auth_failures.get(openid, [])
                if now - ts <= self.EMBY_AUTH_FAILURE_WINDOW
            ]
            self._emby_auth_failures[openid] = failures
            if len(failures) >= self.EMBY_AUTH_MAX_FAILURES:
                return False, (
                    "认证失败次数过多，请 10 分钟后再试；"
                    "如需退出认证可发送「取消」。"
                )
            if hmac.compare_digest(
                str(supplied).strip(), self._emby_register_code
            ):
                self._emby_auth_failures.pop(openid, None)
                self._emby_auth_pending.pop(openid, None)
                return True, ""
            failures.append(now)
            self._emby_auth_failures[openid] = failures
            self._emby_auth_pending[openid] = now
            remaining = self.EMBY_AUTH_MAX_FAILURES - len(failures)
        if remaining <= 0:
            return False, "认证失败次数已达上限，请 10 分钟后再试。"
        return (
            False,
            f"注册认证码错误（还可以再试 {remaining} 次），"
            "请重新回复认证码，或发送「取消」退出。",
        )

    def _wizarr_configured(self) -> bool:
        """Wizarr 地址与 API Key 都已配置时启用 Emby 注册。"""
        return bool(self._wizarr_url and self._wizarr_api_key)

    @staticmethod
    def _invitation_code(item: Dict[str, Any]) -> str:
        """从 Wizarr 邀请对象提取邀请码，兼容只返回 url 的旧版本。"""
        code = str(item.get("code") or "").strip()
        if code:
            return code
        url = str(item.get("url") or "").strip()
        if "/j/" in url:
            tail = url.split("/j/", 1)[1]
            return tail.split("?", 1)[0].split("/", 1)[0].strip()
        return ""

    def _remember_invitation_code(self, code: str, openid: str) -> None:
        """持久化公众号创建邀请的 code 与 OpenID 对应关系。"""
        code = str(code or "").strip()
        openid = str(openid or "").strip()
        if not code or not openid:
            return
        now = int(time.time())
        with self._lock:
            try:
                stored = self.get_data("emby_invitation_codes")
            except Exception as err:
                logger.warning(f"读取 Emby 邀请码映射失败：{err}")
                stored = None
            mapping: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
            # 清理超过 30 天的旧邀请码，避免数据无限增长。
            for key, value in list(mapping.items()):
                if not isinstance(value, dict):
                    mapping.pop(key, None)
                    continue
                try:
                    created_at = int(value.get("created_at") or 0)
                except (TypeError, ValueError):
                    created_at = 0
                if created_at and now - created_at > 30 * 86400:
                    mapping.pop(key, None)
            mapping[code] = {"openid": openid, "created_at": now}
            try:
                self.save_data("emby_invitation_codes", mapping)
            except Exception as err:
                logger.warning(f"保存 Emby 邀请码映射失败：{err}")

    def _register_emby(self, openid: str) -> str:
        """通过 Wizarr API 创建一条单人 Emby 注册邀请并返回链接。"""
        if not self._wizarr_configured():
            return "Emby 注册服务尚未配置，请联系管理员。"
        server_ids, error = self._wizarr_emby_servers()
        if error:
            return f"获取 Emby 注册链接失败：{error}"
        payload: Dict[str, Any] = {
            "server_ids": list(server_ids or []),
            "expires_in_days": self._wizarr_expires_days,
            "duration": self._wizarr_duration,
            "unlimited": False,
            "label": f"公众号 {openid}"[:100],
        }
        data, error = self._wizarr_post("/api/invitations", payload)
        if error:
            return f"获取 Emby 注册链接失败：{error}"
        invitation = data.get("invitation") if isinstance(data, dict) else None
        if not isinstance(invitation, dict):
            return "获取 Emby 注册链接失败：Wizarr 返回格式异常"
        relative_url = str(invitation.get("url") or "").strip()
        code = self._invitation_code(invitation)
        if code:
            # 不同版本的 Wizarr 可能不支持或隐藏 label，记录邀请码与 OpenID 对应关系。
            self._remember_invitation_code(code, openid)
        if not relative_url and code:
            relative_url = f"/j/{code}"
        link = self._build_wizarr_link(relative_url)
        if not link:
            return "获取 Emby 注册链接失败：Wizarr 未返回有效链接"
        expiry_text = f"{self._wizarr_expires_days} 天内有效"
        duration_text = (
            "账号长期有效"
            if self._wizarr_duration == "unlimited"
            else f"账号有效期 {self._wizarr_duration} 天"
        )
        return (
            "你的 Emby 注册链接（限 1 人使用）：\n"
            f"{link}\n"
            f"链接{expiry_text}，{duration_text}。\n"
            "打开链接后按页面提示填写账号信息即可完成注册。"
        )

    def _wizarr_emby_servers(self) -> Tuple[Optional[List[int]], str]:
        """确定要创建邀请的 Wizarr 服务器，优先使用配置的 ID。"""
        if self._wizarr_server_ids:
            return list(self._wizarr_server_ids), ""
        data, error = self._wizarr_get("/api/servers")
        if error:
            return None, f"获取 Wizarr 服务器列表失败：{error}"
        servers = data.get("servers") if isinstance(data, dict) else None
        candidates: List[int] = []
        if isinstance(servers, list):
            for server in servers:
                if not isinstance(server, dict):
                    continue
                if server.get("verified") is False:
                    continue
                if str(server.get("server_type") or "").strip().lower() != "emby":
                    continue
                server_id = server.get("id")
                try:
                    parsed = int(server_id)
                except (TypeError, ValueError):
                    continue
                if parsed > 0 and parsed not in candidates:
                    candidates.append(parsed)
        if not candidates:
            return None, (
                "Wizarr 中没有可用的 Emby 服务器，"
                "请在插件中填写 Wizarr 服务器 ID 后重试。"
            )
        return [candidates[0]], ""

    def _build_wizarr_link(self, relative_url: str) -> str:
        """把 Wizarr 返回的邀请路径拼成粉丝可打开的完整链接。"""
        url = str(relative_url or "").strip()
        if not url:
            return ""
        if url.startswith(("http://", "https://")):
            return url
        base = self._wizarr_public_url or self._wizarr_url
        if not base:
            return ""
        return f"{base}/{url.lstrip('/')}"

    def _wizarr_get(self, path: str) -> Tuple[Optional[Dict[str, Any]], str]:
        """调用 Wizarr GET 接口。"""
        return self._wizarr_request("GET", path)

    def _wizarr_post(
        self, path: str, payload: Dict[str, Any]
    ) -> Tuple[Optional[Dict[str, Any]], str]:
        """调用 Wizarr POST 接口。"""
        return self._wizarr_request("POST", path, payload)

    def _wizarr_request(
        self,
        method: str,
        path: str,
        payload: Optional[Dict[str, Any]] = None,
    ) -> Tuple[Optional[Dict[str, Any]], str]:
        """统一调用 Wizarr REST API，不记录 API Key。"""
        if not self._wizarr_configured():
            return None, "未配置 Wizarr"
        url = f"{self._wizarr_url}{path}"
        headers = {
            "X-API-Key": self._wizarr_api_key,
            "Accept": "application/json",
        }
        if method.upper() != "GET":
            # RequestUtils 传入 headers 时不会额外合并 content_type，这里显式声明 JSON。
            headers["Content-Type"] = "application/json"
        try:
            if method.upper() == "GET":
                response = RequestUtils(headers=headers).get_res(url)
            else:
                response = RequestUtils(headers=headers).post_res(
                    url,
                    json=payload or {},
                    allow_redirects=False,
                )
        except Exception as err:
            logger.error(f"调用 Wizarr 接口异常：{method} {path} {err}")
            return None, "连接 Wizarr 失败"
        if response is None:
            return None, "连接 Wizarr 失败"
        status_code = getattr(response, "status_code", 0)
        try:
            data = response.json()
        except Exception:
            data = None
        if status_code in (200, 201):
            if not isinstance(data, dict):
                return None, "Wizarr 返回格式异常"
            return data, ""
        message = ""
        if isinstance(data, dict):
            message = str(data.get("error") or data.get("message") or "").strip()
        if status_code in (401, 403):
            logger.warning(f"Wizarr API 鉴权失败：HTTP {status_code}")
            return None, "Wizarr API Key 无效或无权限"
        logger.warning(
            f"Wizarr 接口返回异常：{method} {path} HTTP {status_code}"
            + (f"：{message}" if message else "")
        )
        return None, message or f"HTTP {status_code}"

    def poll_emby_registrations(self) -> None:
        """轮询 Wizarr 用户与邀请列表，关联 OpenID 并发送新用户注册通知。"""
        if not (
            self._enabled
            and self._wizarr_configured()
            and (self._emby_notify or self._emby_auto_authorize)
        ):
            return
        data, error = self._wizarr_get("/api/users")
        if error:
            logger.warning(f"轮询 Wizarr 用户列表失败：{error}")
            return
        users = data.get("users") if isinstance(data, dict) else None
        if not isinstance(users, list):
            logger.warning("轮询 Wizarr 用户列表失败：返回格式异常")
            return
        if self._emby_auto_authorize:
            self._sync_emby_identities(users)
        if not self._emby_notify:
            return
        keyed_users: Dict[str, Dict[str, Any]] = {}
        for user in users:
            if not isinstance(user, dict):
                continue
            key = self._wizarr_user_key(user)
            if key:
                keyed_users[key] = user
        current_keys = set(keyed_users)
        stored = self.get_data("emby_seen_users")
        baseline = (
            not isinstance(stored, dict)
            or stored.get("url") != self._wizarr_url
            or not isinstance(stored.get("ids"), list)
        )
        seen = (
            set()
            if baseline
            else {str(item) for item in stored.get("ids", [])}
        )
        new_keys = [] if baseline else sorted(current_keys - seen)
        if baseline or seen != current_keys:
            self.save_data(
                "emby_seen_users",
                {
                    "url": self._wizarr_url,
                    "ids": sorted(current_keys),
                },
            )
        if new_keys:
            self._notify_new_emby_users(
                [keyed_users[key] for key in new_keys]
            )

    def _sync_emby_identities(self, users: List[Dict[str, Any]]) -> None:
        """按 Wizarr 已使用邀请与用户列表维护 OpenID → Emby 账号关联。"""
        invitations: Optional[List[Any]] = None
        data, error = self._wizarr_get("/api/invitations")
        if error:
            logger.warning(f"轮询 Wizarr 邀请列表失败：{error}")
        elif isinstance(data, dict) and isinstance(data.get("invitations"), list):
            invitations = data.get("invitations")

        stored = self.get_data("emby_identities")
        identities: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
        try:
            stored_codes = self.get_data("emby_invitation_codes")
        except Exception as err:
            logger.warning(f"读取 Emby 邀请码映射失败：{err}")
            stored_codes = None
        invite_codes: Dict[str, Any] = (
            dict(stored_codes) if isinstance(stored_codes, dict) else {}
        )
        codes_changed = False
        changed = False
        users_by_id: Dict[str, Dict[str, Any]] = {}
        users_by_name: Dict[str, List[Dict[str, Any]]] = {}
        for user in users:
            if not isinstance(user, dict):
                continue
            user_id = str(user.get("id") or "").strip()
            username = str(user.get("username") or "").strip()
            if user_id:
                users_by_id[user_id] = user
            if username:
                users_by_name.setdefault(username, []).append(user)

        # 1) 从公众号发出且已被使用的 Wizarr 邀请中建立关联。
        if invitations is not None:
            for item in invitations:
                if not isinstance(item, dict):
                    continue
                status = str(item.get("status") or "").strip().lower()
                if status != "used" and not (not status and item.get("used")):
                    continue
                label = str(item.get("label") or "").strip()
                openid = ""
                if label.startswith(self.EMBY_LINK_LABEL_PREFIX):
                    openid = label[len(self.EMBY_LINK_LABEL_PREFIX):].strip()
                code = self._invitation_code(item)
                if not openid and code:
                    record = invite_codes.get(code)
                    if isinstance(record, dict):
                        openid = str(record.get("openid") or "").strip()
                    elif isinstance(record, str):
                        openid = record.strip()
                used_by_raw = str(item.get("used_by") or "").strip()
                if not openid or not used_by_raw:
                    continue
                existing = identities.get(openid)
                server_names = item.get("server_names")
                server_hint = ""
                if isinstance(server_names, list) and server_names:
                    server_hint = str(server_names[0] or "").strip()
                # 新版 Wizarr 的 API 可能把 User 关系对象序列化成 "<User 16>"，
                # 此时直接按用户 ID 匹配，而不是把该字符串当作用户名。
                id_match = re.fullmatch(r"<User\s+(\d+)>", used_by_raw)
                matched: Optional[Dict[str, Any]] = None
                used_by = used_by_raw
                if id_match:
                    matched = users_by_id.get(id_match.group(1))
                    if matched is not None:
                        used_by = str(matched.get("username") or used_by_raw).strip()
                candidates: List[Dict[str, Any]] = []
                if matched is None:
                    candidates = users_by_name.get(used_by) or []
                    if server_hint:
                        for user in candidates:
                            if str(user.get("server") or "").strip() == server_hint:
                                matched = user
                                break
                    if matched is None and candidates:
                        matched = candidates[0]
                if isinstance(existing, dict):
                    existing_uid = str(existing.get("wizarr_user_id") or "").strip()
                    existing_name = str(existing.get("username") or "").strip()
                    if (
                        (existing_uid and existing_uid in users_by_id)
                        or (not existing_uid and existing_name in users_by_name)
                    ):
                        if code and code in invite_codes:
                            invite_codes.pop(code, None)
                            codes_changed = True
                        continue
                    if matched is None:
                        # 旧关联账号已不在用户列表，交给后续校验统一收回。
                        continue
                linked_at = int(time.time())
                if isinstance(existing, dict) and existing.get("linked_at"):
                    try:
                        linked_at = int(existing.get("linked_at"))
                    except (TypeError, ValueError):
                        pass
                entry = {
                    "openid": openid,
                    "username": used_by,
                    "server": str(
                        (matched or {}).get("server") or server_hint or ""
                    ).strip(),
                    "wizarr_user_id": str(
                        (matched or {}).get("id") or ""
                    ).strip(),
                    "linked_at": linked_at,
                }
                if existing != entry:
                    identities[openid] = entry
                    changed = True
                    logger.info(
                        f"公众号 OpenID {openid} 已关联 Emby 用户 {used_by}"
                    )
                if matched is not None and code and code in invite_codes:
                    # 已确认使用的公众号邀请码不再需要保留。
                    invite_codes.pop(code, None)
                    codes_changed = True

        # 2) 校验已有关系，Wizarr/Emby 用户已删除时收回自动订阅权限。
        for openid in list(identities):
            entry = identities.get(openid)
            if not isinstance(entry, dict):
                identities.pop(openid, None)
                changed = True
                continue
            user_id = str(entry.get("wizarr_user_id") or "").strip()
            username = str(entry.get("username") or "").strip()
            active = True
            if user_id:
                active = user_id in users_by_id
            elif username:
                matches = users_by_name.get(username) or []
                if matches:
                    matched_id = str(matches[0].get("id") or "").strip()
                    if matched_id:
                        updated = dict(entry)
                        updated["wizarr_user_id"] = matched_id
                        identities[openid] = updated
                        changed = True
                else:
                    active = False
            else:
                active = False
            if not active:
                identities.pop(openid, None)
                changed = True
                logger.info(
                    f"公众号 OpenID {openid} 关联的 Emby 用户已不存在，"
                    "已收回自动订阅权限"
                )

        if changed:
            self.save_data("emby_identities", identities)
        if codes_changed:
            self.save_data("emby_invitation_codes", invite_codes)
        linked = {
            str(openid)
            for openid, entry in identities.items()
            if openid and isinstance(entry, dict) and entry.get("username")
        }
        with self._lock:
            self._emby_linked_openids = linked

    @staticmethod
    def _wizarr_user_key(user: Dict[str, Any]) -> str:
        """为 Wizarr 用户生成去重标识。"""
        user_id = user.get("id")
        if user_id is not None and str(user_id).strip():
            return str(user_id).strip()
        parts = [
            str(user.get(field) or "").strip()
            for field in ("username", "email", "server", "created_at")
        ]
        return "|".join(parts) if any(parts) else ""

    def _notify_new_emby_users(self, users: List[Dict[str, Any]]) -> None:
        """发送 Emby 新用户注册通知。"""
        title = "Emby 新用户注册通知"
        blocks = [self._format_wizarr_user(user) for user in users]
        header = (
            f"检测到 {len(users)} 位新用户完成 Emby 注册："
            if len(users) > 1
            else "有新用户完成 Emby 注册："
        )
        text = f"{header}\n\n" + "\n\n".join(blocks)
        target = self._emby_notify_openid
        if target:
            self._remember_result(target, f"{title}\n{text}")
        try:
            self.post_message(mtype=MessageType.Plugin, title=title, text=text)
        except Exception as err:
            logger.error(f"发送 Emby 注册通知到 MoviePilot 失败：{err}")
        if target:
            if self._can_push():
                sent = self._send_custom_message(target, f"{title}\n{text}")
                if not sent:
                    logger.warning(
                        "Emby 注册通知的公众号客服消息发送失败，"
                        "请检查 AppID/AppSecret 与 48 小时互动窗口；"
                        "管理员可发送「结果」查看最近一次通知"
                    )
            else:
                logger.warning(
                    "已配置 Emby 注册通知 OpenID，但未配置公众号 AppID/AppSecret，"
                    "无法发送客服消息"
                )

    @staticmethod
    def _format_wizarr_user(user: Dict[str, Any]) -> str:
        """格式化 Wizarr 用户信息用于注册通知。"""
        username = str(user.get("username") or "未知用户").strip()
        server = str(user.get("server") or "").strip()
        server_type = str(user.get("server_type") or "").strip()
        email = str(user.get("email") or "").strip()
        expires = str(user.get("expires") or "").strip()
        created_at = str(user.get("created_at") or "").strip()
        lines = [f"用户名：{username}"]
        if server:
            type_text = f"（{server_type}）" if server_type else ""
            lines.append(f"服务器：{server}{type_text}")
        if email:
            lines.append(f"邮箱：{email}")
        lines.append(f"有效期：{expires or '长期有效'}")
        if created_at:
            lines.append(f"注册时间：{created_at}")
        return "\n".join(lines)

    @staticmethod
    def _help_text() -> str:
        """返回公众号使用说明。"""
        return (
            "公众号订阅使用说明\n"
            "搜索并订阅（片名可以指定季数）：\n"
            "  搜 三体\n"
            "  搜 三体 第二季\n"
            "多个结果时回复编号选择：\n"
            "  1      订阅第 1 个结果\n"
            "  1 2    订阅第 1 个结果的第 2 季\n"
            "其他命令：\n"
            "  /绑定  获取 Emby 门户登录绑定码\n"
            "  /解绑小程序  解除微信一键登录关联\n"
            "  /id   查看自己的 OpenID\n"
            "  结果  查看最近一次处理结果\n"
            "  取消  取消当前候选\n"
            "Emby 注册：\n"
            "  /emby 获取 Emby 注册链接（需输入认证码）\n"
        )

    # ---------- Emby 门户（Native Shell H5） ----------

    def _portal_json_response(
        self, payload: Dict[str, Any], status_code: int = 200
    ) -> Response:
        """以统一 JSON 包装返回门户接口结果。"""
        return Response(
            content=json.dumps(payload, ensure_ascii=False, separators=(",", ":")),
            media_type="application/json",
            status_code=status_code,
            headers={"Cache-Control": "no-store"},
        )

    def _portal_ok(self, data: Any = None, message: str = "") -> Response:
        """返回门户成功响应。"""
        return self._portal_json_response(
            {"success": True, "data": data, "message": message}
        )

    def _portal_error(self, message: str, status_code: int = 400) -> Response:
        """返回门户错误响应。"""
        return self._portal_json_response(
            {"success": False, "data": None, "message": message}, status_code
        )

    @staticmethod
    async def _portal_read_json(request: Request) -> Dict[str, Any]:
        """读取门户接口 JSON 请求体，异常时返回空对象。"""
        try:
            raw = await request.json()
        except Exception:
            return {}
        return raw if isinstance(raw, dict) else {}

    @staticmethod
    def _enum_value(value: Any) -> Any:
        """把枚举转换为可 JSON 序列化的值。"""
        return value.value if isinstance(value, Enum) else value

    @staticmethod
    def _portal_dump(obj: Any) -> Dict[str, Any]:
        """兼容 Pydantic v2/v1 模型、字典与普通对象的数据提取。"""
        if obj is None:
            return {}
        if isinstance(obj, dict):
            return dict(obj)
        model_dump = getattr(obj, "model_dump", None)
        if callable(model_dump):
            try:
                data = model_dump()
                if isinstance(data, dict):
                    return data
            except Exception:
                pass
        dict_method = getattr(obj, "dict", None)
        if callable(dict_method):
            try:
                data = dict_method()
                if isinstance(data, dict):
                    return data
            except Exception:
                pass
        if hasattr(obj, "__dict__"):
            try:
                return dict(vars(obj))
            except Exception:
                return {}
        return {}

    def _portal_secret(self) -> str:
        """读取或生成门户图片代理签名密钥。"""
        cached = getattr(self, "_portal_secret_cache", None)
        if cached:
            return str(cached)
        secret = ""
        try:
            stored = self.get_data("portal_secret")
            if isinstance(stored, str):
                secret = stored.strip()
        except Exception as err:
            logger.warning(f"读取门户签名密钥失败：{err}")
        if not secret:
            secret = secrets.token_urlsafe(32)
            try:
                self.save_data("portal_secret", secret)
            except Exception as err:
                logger.warning(f"保存门户签名密钥失败：{err}")
        self._portal_secret_cache = secret
        return secret

    def _portal_image_url(self, url: Any) -> Optional[str]:
        """将远程图片地址转换为带签名的门户图片代理地址。"""
        if url is None:
            return None
        text = str(url).strip()
        if not text:
            return None
        if text.startswith(f"{self.PORTAL_API_PREFIX}/portal/image"):
            return text
        if not text.startswith(("http://", "https://")):
            return text
        payload = (
            base64.urlsafe_b64encode(text.encode("utf-8"))
            .decode("ascii")
            .rstrip("=")
        )
        signature = hmac.new(
            self._portal_secret().encode("utf-8"),
            payload.encode("ascii"),
            hashlib.sha256,
        ).hexdigest()
        return (
            f"{self.PORTAL_API_PREFIX}/portal/image"
            f"?u={quote(payload, safe='')}&s={signature}"
        )

    def api_portal_image(self, request: Request) -> Response:
        """代理已签名的远程海报图片，避免客户端跨域或混合内容问题。"""
        self._ensure_state()
        payload = request.query_params.get("u", "")
        signature = request.query_params.get("s", "")
        if not payload or not signature:
            return Response(status_code=400)
        expected = hmac.new(
            self._portal_secret().encode("utf-8"),
            payload.encode("ascii"),
            hashlib.sha256,
        ).hexdigest()
        if not hmac.compare_digest(signature, expected):
            return Response(status_code=403)
        try:
            padded = payload + "=" * (-len(payload) % 4)
            target = base64.urlsafe_b64decode(padded.encode("ascii")).decode("utf-8")
        except Exception:
            return Response(status_code=400)
        parsed = urlparse(target)
        if parsed.scheme not in {"http", "https"} or not parsed.netloc:
            return Response(status_code=400)
        fetch_target = self._portal_append_image_api_key(target)
        try:
            res = RequestUtils().get_res(fetch_target)
        except Exception as err:
            logger.debug(f"门户图片代理请求失败：{parsed.netloc} {err}")
            return Response(status_code=404)
        if res is None or int(getattr(res, "status_code", 0) or 0) != 200:
            return Response(status_code=404)
        content = getattr(res, "content", b"")
        if isinstance(content, str):
            content = content.encode("utf-8")
        if not content:
            return Response(status_code=404)
        headers = getattr(res, "headers", None) or {}
        raw_type = ""
        if hasattr(headers, "get"):
            raw_type = headers.get("Content-Type") or headers.get("content-type") or ""
        content_type = str(raw_type).split(";")[0].strip().lower()
        if not content_type.startswith("image/"):
            content_type = "image/jpeg"
        return Response(
            content=content,
            media_type=content_type,
            headers={"Cache-Control": "public, max-age=86400"},
        )

    def _portal_append_image_api_key(self, target: str) -> str:
        """为匹配 Emby/Jellyfin 配置的图片地址补充 API Key，不向外暴露密钥。"""
        parsed = urlparse(target)
        if "api_key=" in parsed.query:
            return target
        try:
            configs = MediaServerHelper().get_configs() or {}
        except Exception:
            return target
        if not isinstance(configs, dict):
            return target
        target_origin = f"{parsed.scheme}://{parsed.netloc}".lower()
        for conf in configs.values():
            cfg = getattr(conf, "config", None)
            if not isinstance(cfg, dict):
                continue
            apikey = str(cfg.get("apikey") or cfg.get("api_key") or "").strip()
            if not apikey:
                continue
            for base in (cfg.get("host"), cfg.get("play_host")):
                text = str(base or "").strip()
                if not text:
                    continue
                if not text.startswith(("http://", "https://")):
                    text = f"http://{text}"
                base_parsed = urlparse(text)
                base_origin = f"{base_parsed.scheme}://{base_parsed.netloc}".lower()
                if base_origin != target_origin:
                    continue
                separator = "&" if parsed.query else "?"
                return f"{target}{separator}api_key={quote(apikey, safe='')}"
        return target

    def _portal_session_token(self, request: Request) -> str:
        """从 Authorization 或 X-Portal-Token 请求头读取门户会话 Token。"""
        headers = getattr(request, "headers", None) or {}
        auth = ""
        portal = ""
        if hasattr(headers, "get"):
            auth = headers.get("authorization") or headers.get("Authorization") or ""
            portal = (
                headers.get("x-portal-token")
                or headers.get("X-Portal-Token")
                or ""
            )
        auth = str(auth).strip()
        if auth.lower().startswith("bearer "):
            return auth[7:].strip()
        return str(portal).strip()

    def _portal_load_sessions(self) -> Dict[str, Any]:
        """读取持久化的门户会话表。"""
        try:
            stored = self.get_data("portal_sessions")
        except Exception as err:
            logger.warning(f"读取门户会话失败：{err}")
            stored = None
        return dict(stored) if isinstance(stored, dict) else {}

    def _portal_save_sessions(self, sessions: Dict[str, Any]) -> None:
        """持久化门户会话表。"""
        try:
            self.save_data("portal_sessions", sessions)
        except Exception as err:
            logger.warning(f"保存门户会话失败：{err}")

    def _get_emby_identity(self, openid: str) -> Optional[Dict[str, Any]]:
        """读取 OpenID 当前有效的 Emby 关联记录。"""
        if not openid:
            return None
        try:
            stored = self.get_data("emby_identities")
        except Exception as err:
            logger.warning(f"读取 Emby 账号关联数据失败：{err}")
            return None
        if not isinstance(stored, dict):
            return None
        entry = stored.get(openid)
        if isinstance(entry, dict) and str(entry.get("username") or "").strip():
            return entry
        return None

    def _portal_identity(self, openid: str) -> Optional[Dict[str, Any]]:
        """读取门户可用身份：优先真实 Emby 关联，其次公众号白名单。"""
        identity = self._get_emby_identity(openid)
        if identity is not None and (self._emby_auto_authorize or openid in self._openids):
            return identity
        if openid and openid in self._openids:
            return {
                "openid": openid,
                "username": "已授权用户",
                "server": "",
                "whitelist": True,
            }
        return None

    def _create_portal_session(
        self, openid: str, identity: Dict[str, Any], link_id: str = ""
    ) -> str:
        """在锁内创建会话；微信会话固定到本次关联，不能在解绑后复活。"""
        token = secrets.token_urlsafe(32)
        digest = hashlib.sha256(token.encode("utf-8")).hexdigest()
        now = time.time()
        sessions = self._portal_load_sessions()
        active: Dict[str, Any] = {}
        for key, entry in sessions.items():
            if not isinstance(entry, dict):
                continue
            try:
                expires_at = float(entry.get("expires_at") or 0)
            except (TypeError, ValueError):
                expires_at = 0
            if expires_at > now:
                active[str(key)] = entry
        if len(active) >= self.PORTAL_MAX_SESSIONS:
            ordered = sorted(
                active.items(),
                key=lambda item: float(item[1].get("created_at") or 0),
            )
            overflow = len(active) - self.PORTAL_MAX_SESSIONS + 1
            for key, _ in ordered[:overflow]:
                active.pop(key, None)
        active[digest] = {
            "openid": openid,
            "username": str(identity.get("username") or "").strip(),
            "server": str(identity.get("server") or "").strip(),
            "created_at": now,
            "expires_at": now + self.PORTAL_SESSION_TTL,
            "mini_link_id": link_id,
        }
        self._portal_save_sessions(active)
        return token

    def _portal_authenticate(
        self, request: Request
    ) -> Tuple[Optional[Dict[str, Any]], Optional[Response]]:
        """串行读写会话与关联，避免刷新会话时覆盖并发的退出操作。"""
        with self._lock:
            return self._portal_check_session(request)

    def _portal_check_session(self, request: Request):
        token = self._portal_session_token(request)
        if not token:
            return None, self._portal_error("请先登录 Emby 门户", 401)
        digest = hashlib.sha256(token.encode("utf-8")).hexdigest()
        sessions = self._portal_load_sessions()
        entry = sessions.get(digest)
        if not isinstance(entry, dict):
            return None, self._portal_error(
                "登录已失效，请在公众号发送「绑定」重新获取绑定码", 401
            )
        now = time.time()
        try:
            expires_at = float(entry.get("expires_at") or 0)
        except (TypeError, ValueError):
            expires_at = 0
        if expires_at <= now:
            sessions.pop(digest, None)
            self._portal_save_sessions(sessions)
            return None, self._portal_error(
                "登录已过期，请在公众号发送「绑定」重新获取绑定码", 401
            )
        openid = str(entry.get("openid") or "").strip()
        identity = self._portal_identity(openid)
        link_id = entry.get("mini_link_id")
        if link_id:
            link = self._mini_links().get(openid, {})
            if link.get("id") != link_id or link.get("appid") != self._mini_appid:
                identity = None
        if not openid or not identity:
            sessions.pop(digest, None)
            self._portal_save_sessions(sessions)
            return None, self._portal_error(
                "门户访问权限已解除或失效，请在公众号重新发送「绑定」", 401
            )
        username = str(identity.get("username") or "").strip()
        server = str(identity.get("server") or "").strip()
        if entry.get("username") != username or entry.get("server") != server:
            updated = dict(entry)
            updated["username"] = username
            updated["server"] = server
            sessions[digest] = updated
            self._portal_save_sessions(sessions)
        return {
            "token_hash": digest,
            "mini_link_id": link_id,
            "openid": openid,
            "username": username,
            "server": server,
        }, None

    def _portal_user_payload(self, identity: Dict[str, Any]) -> Dict[str, Any]:
        """构造返回给门户前端的用户信息。"""
        return {
            "username": str(identity.get("username") or "").strip(),
            "server": str(identity.get("server") or "").strip(),
            **({"wechat_linked": True} if identity.get("mini_link_id") else {}),
        }

    def _portal_client_key(self, request: Request) -> str:
        """识别登录请求来源，优先使用反向代理传入的真实客户端地址。"""
        headers = getattr(request, "headers", None) or {}
        forwarded = ""
        real_ip = ""
        if hasattr(headers, "get"):
            forwarded = (
                headers.get("x-forwarded-for")
                or headers.get("X-Forwarded-For")
                or ""
            )
            real_ip = headers.get("x-real-ip") or headers.get("X-Real-IP") or ""
        if forwarded:
            first = str(forwarded).split(",")[0].strip()
            if first:
                return first
        if real_ip:
            return str(real_ip).strip()
        client = getattr(request, "client", None)
        host = getattr(client, "host", None) if client is not None else None
        return str(host or "unknown").strip() or "unknown"

    def _portal_login_blocked(self, key: str) -> bool:
        """检查来源是否因连续输错绑定码被暂时限制。"""
        now = time.time()
        with self._lock:
            attempts = [
                ts
                for ts in self._portal_login_failures.get(key, [])
                if now - ts <= self.PORTAL_LOGIN_FAILURE_WINDOW
            ]
            if attempts:
                self._portal_login_failures[key] = attempts
            else:
                self._portal_login_failures.pop(key, None)
            return len(attempts) >= self.PORTAL_LOGIN_FAILURE_LIMIT

    def _portal_record_login_failure(self, key: str) -> None:
        """记录一次绑定码登录失败。"""
        now = time.time()
        with self._lock:
            attempts = [
                ts
                for ts in self._portal_login_failures.get(key, [])
                if now - ts <= self.PORTAL_LOGIN_FAILURE_WINDOW
            ]
            attempts.append(now)
            self._portal_login_failures[key] = attempts

    def _portal_clear_login_failures(self, key: str) -> None:
        """登录成功后清除来源的失败记录。"""
        with self._lock:
            self._portal_login_failures.pop(key, None)

    def _issue_portal_bind_code(self, openid: str) -> str:
        """为指定 OpenID 生成一次性 6 位门户绑定码。"""
        now = time.time()
        code = ""
        with self._lock:
            active: Dict[str, Dict[str, Any]] = {}
            for key, record in self._portal_bind_codes.items():
                if not isinstance(record, dict):
                    continue
                try:
                    expires_at = float(record.get("expires_at") or 0)
                except (TypeError, ValueError):
                    expires_at = 0
                if expires_at <= now:
                    continue
                if str(record.get("openid") or "") == openid:
                    continue
                active[key] = record
            for _ in range(32):
                candidate = str(secrets.randbelow(900000) + 100000)
                if candidate not in active:
                    code = candidate
                    break
            if not code:
                code = str(secrets.randbelow(900000) + 100000)
            active[code] = {
                "openid": openid,
                "expires_at": now + self.PORTAL_BIND_TTL,
            }
            self._portal_bind_codes = active
        return code

    def _consume_portal_bind_code(self, supplied: Any) -> Optional[str]:
        """校验并消费一次性门户绑定码，返回对应 OpenID。"""
        code = re.sub(r"\D", "", str(supplied or ""))
        if not code:
            return None
        now = time.time()
        with self._lock:
            for key, record in list(self._portal_bind_codes.items()):
                if not isinstance(record, dict):
                    self._portal_bind_codes.pop(key, None)
                    continue
                try:
                    expires_at = float(record.get("expires_at") or 0)
                except (TypeError, ValueError):
                    expires_at = 0
                if expires_at <= now:
                    self._portal_bind_codes.pop(key, None)
                    continue
                if hmac.compare_digest(key, code):
                    openid = str(record.get("openid") or "").strip()
                    self._portal_bind_codes.pop(key, None)
                    return openid or None
        return None

    def _handle_portal_bind_command(self, openid: str) -> Dict[str, Any]:
        """处理公众号 /绑定 指令，向已关联 Emby 的用户发放门户绑定码。"""
        if not self._is_allowed(openid):
            if self._emby_auto_authorize and self._wizarr_configured():
                try:
                    self.poll_emby_registrations()
                except Exception as err:
                    logger.warning(f"处理门户绑定时同步 Emby 关联失败：{err}")
            if not self._is_allowed(openid):
                return {"silent": True}
        identity = self._portal_identity(openid)
        if identity is None:
            return {
                "reply": (
                    "Emby 门户仅对公众号白名单用户或已关联 Emby 账号的用户开放。\n"
                    "请先将 OpenID 加入白名单，或发送 /emby 完成 Emby 注册后，再发送「绑定」获取登录绑定码。"
                )
            }
        code = self._issue_portal_bind_code(openid)
        return {
            "reply": (
                f"Emby 门户登录绑定码：{code}\n"
                "5 分钟内有效，且只能使用一次。\n"
                "仅在自己的门户中输入，切勿转发。首次在小程序选择「绑定微信并登录」，以后可微信一键登录。"
            )
        }

    def _mini_links(self) -> Dict[str, Dict[str, str]]:
        """公众号 OpenID → 本次小程序关联；不持久化微信返回的会话密钥。"""
        stored = self.get_data("portal_mini_links")
        if not isinstance(stored, dict):
            return {}
        return {k: v for k, v in stored.items() if isinstance(v, dict) and v.get("id")}

    def _unlink_mini(self, openid: str) -> str:
        """移除关联即使该关联签发的所有会话失效，不影响普通绑定码登录。"""
        links = self._mini_links()
        if not links.pop(openid, None):
            return "尚未关联小程序微信登录。"
        self.save_data("portal_mini_links", links)
        if openid in self._mini_links():
            return "解除失败，请稍后重试。"
        return "已解除微信一键登录关联，不影响 Emby 账号和订阅。"

    def _exchange_mini_code(self, appid: str, secret: str, code: str) -> str:
        """仅信任微信服务端返回的身份；不记录临时码、密钥或微信响应。"""
        try:
            response = RequestUtils(
                timeout=10, verify=True, **self._wechat_request_kwargs()
            ).get_res(
                f"{self.WECHAT_API_BASE}/sns/jscode2session",
                params={"appid": appid, "secret": secret, "js_code": code,
                        "grant_type": "authorization_code"},
                allow_redirects=False,
            )
            if response is None or response.status_code != 200:
                return ""
            data = response.json()
        except Exception:
            logger.warning("小程序登录校验失败，请检查微信接口网络与代理配置")
            return ""
        if not isinstance(data, dict) or data.get("errcode", 0) != 0:
            if isinstance(data, dict) and isinstance(data.get("errcode"), int):
                logger.warning(f"小程序登录校验失败：errcode={data['errcode']}")
            return ""
        subject = data.get("openid")
        if not isinstance(subject, str) or not subject.strip():
            return ""
        return hashlib.sha256(f"{appid}:{subject.strip()}".encode()).hexdigest()

    async def api_portal_wechat_login(self, request: Request) -> Response:
        """用微信临时码换取小程序身份；首次绑定另需公众号一次性码。"""
        self._ensure_state()
        appid, secret = self._mini_appid, self._mini_appsecret
        if not self._enabled or not appid or not secret:
            return self._portal_error("微信登录未启用，请选择「仅用绑定码登录」", 503)
        client = self._portal_client_key(request)
        if self._portal_login_blocked(client):
            return self._portal_error("登录尝试过于频繁，请稍后再试", 429)
        body = await self._portal_read_json(request)
        js_code = body.get("js_code")
        if not isinstance(js_code, str) or not 1 <= len(js_code.strip()) <= 256:
            return self._portal_error("请在微信小程序内重新登录", 400)
        code = body.get("code")
        if "code" in body and (not isinstance(code, str) or not re.fullmatch(r"[0-9]{6}", code)):
            return self._portal_error("请输入 6 位绑定码", 400)
        subject = await asyncio.to_thread(self._exchange_mini_code, appid, secret, js_code)
        if not subject:
            self._portal_record_login_failure(client)
            return self._portal_error("微信登录失败，请重试或仅用绑定码登录", 502)
        with self._lock:
            if not self._enabled or (appid, secret) != (self._mini_appid, self._mini_appsecret):
                return self._portal_error("登录配置已变更，请重试", 503)
            links = self._mini_links()
            owner = next((key for key, link in links.items() if link.get("subject") == subject), None)
            if code:
                if self._portal_login_blocked(subject) or self._portal_login_blocked(client):
                    return self._portal_error("绑定码尝试过于频繁，请稍后再试", 429)
                openid = self._consume_portal_bind_code(code)
                if not openid:
                    self._portal_record_login_failure(client)
                    self._portal_record_login_failure(subject)
                    return self._portal_error("绑定码无效或已过期，请在公众号重新发送「绑定」", 401)
                if (owner and owner != openid) or (openid in links and owner != openid):
                    return self._portal_error("已有其他关联，请先在原公众号账号发送 /解绑小程序", 409)
            else:
                openid = owner
            if not openid:
                return self._portal_error("首次登录请先输入公众号绑定码，再点「绑定微信并登录」", 403)
            identity = self._portal_identity(openid)
            if not identity:
                return self._portal_error("门户访问权限已失效，请联系管理员", 403)
            if not owner:
                links[openid] = {"appid": appid, "subject": subject, "id": secrets.token_hex(16)}
                self.save_data("portal_mini_links", links)
                if self._mini_links().get(openid) != links[openid]:
                    return self._portal_error("微信关联保存失败，请重新获取绑定码", 503)
            self._portal_clear_login_failures(subject)
            self._portal_clear_login_failures(client)
            return self._portal_login_response(openid, identity, links[openid]["id"])

    async def api_portal_wechat_unlink(self, request: Request) -> Response:
        """仅允许本次微信登录的用户解除自己的关联。"""
        self._ensure_state()
        with self._lock:
            session, error = self._portal_authenticate(request)
            if error is not None:
                return error
            if not session or not session.get("mini_link_id"):
                return self._portal_error("请用微信登录，或在公众号发送 /解绑小程序", 403)
            message = self._unlink_mini(session["openid"])
            if session["openid"] in self._mini_links():
                return self._portal_error(message, 503)
            return self._portal_ok({"unlinked": True}, message)

    def _portal_login_response(self, openid: str, identity: Dict[str, Any], link_id: str = "") -> Response:
        """绑定码与微信登录共用门户会话，客户端不接触小程序 OpenID。"""
        token = self._create_portal_session(openid, identity, link_id)
        user = self._portal_user_payload({**identity, "mini_link_id": link_id})
        return self._portal_ok({"token": token, "user": user})

    async def api_portal_login(self, request: Request) -> Response:
        """使用公众号「绑定」生成的绑定码登录 Emby 门户。"""
        self._ensure_state()
        if not self._enabled:
            return self._portal_error("插件未启用", 503)
        client_key = self._portal_client_key(request)
        if self._portal_login_blocked(client_key):
            return self._portal_error("绑定码尝试过于频繁，请稍后再试", 429)
        body = await self._portal_read_json(request)
        openid = self._consume_portal_bind_code(body.get("code"))
        if not openid:
            self._portal_record_login_failure(client_key)
            return self._portal_error("绑定码无效或已过期，请在公众号重新发送「绑定」", 401)
        identity = self._portal_identity(openid)
        if identity is None:
            self._portal_record_login_failure(client_key)
            return self._portal_error(
                "未找到有效的门户访问权限，请先确认公众号白名单或发送 /emby 完成 Emby 注册",
                403,
            )
        self._portal_clear_login_failures(client_key)
        with self._lock:
            return self._portal_login_response(openid, identity)

    async def api_portal_logout(self, request: Request) -> Response:
        """退出当前门户会话。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        assert session is not None
        digest = str(session.get("token_hash") or "")
        with self._lock:
            sessions = self._portal_load_sessions()
            if sessions.pop(digest, None) is not None:
                self._portal_save_sessions(sessions)
        return self._portal_ok({"logged_out": True})

    async def api_portal_me(self, request: Request) -> Response:
        """返回当前门户登录用户。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        assert session is not None
        return self._portal_ok(self._portal_user_payload(session))

    async def api_portal_subscriptions(self, request: Request) -> Response:
        """返回 MoviePilot 当前订阅列表。"""
        self._ensure_state()
        _session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        page = 1
        count = self.PORTAL_PAGE_SIZE
        try:
            page = max(1, int(request.query_params.get("page") or 1))
        except (TypeError, ValueError):
            page = 1
        try:
            count = int(request.query_params.get("count") or self.PORTAL_PAGE_SIZE)
        except (TypeError, ValueError):
            count = self.PORTAL_PAGE_SIZE
        count = max(1, min(count, 200))
        try:
            result = list_subscriptions(
                page={"page": page, "count": count}
            )
        except Exception as err:
            logger.error(f"门户读取订阅列表失败：{err}")
            return self._portal_error("读取订阅列表失败，请稍后重试", 500)
        raw_items = getattr(result, "items", None)
        if raw_items is None and isinstance(result, dict):
            raw_items = result.get("items")
        items = [
            self._portal_subscription_payload(item) for item in (raw_items or [])
        ]
        total = getattr(result, "total", None)
        if total is None and isinstance(result, dict):
            total = result.get("total")
        return self._portal_ok(
            {
                "items": items,
                "total": int(total or len(items)),
                "page": page,
                "count": count,
            }
        )

    def _portal_subscription_payload(self, item: Any) -> Dict[str, Any]:
        """将订阅快照转换为门户展示数据。"""
        data = self._portal_dump(item)
        mtype = self._media_type(data.get("type"))
        type_label = (
            mtype.value
            if mtype is not None
            else str(self._enum_value(data.get("type")) or "未知")
        )
        source = self._media_source(data.get("media_source"))
        return {
            "id": data.get("id"),
            "name": str(data.get("name") or data.get("keyword") or "").strip(),
            "year": str(data.get("year") or "").strip(),
            "type": type_label,
            "season": data.get("season"),
            "poster": self._portal_image_url(data.get("poster")),
            "backdrop": self._portal_image_url(data.get("backdrop")),
            "vote": data.get("vote"),
            "description": str(data.get("description") or "").strip(),
            "state": str(self._enum_value(data.get("state")) or "").strip(),
            "last_update": str(data.get("last_update") or "").strip(),
            "date": str(data.get("date") or "").strip(),
            "total_episode": data.get("total_episode"),
            "lack_episode": data.get("lack_episode"),
            "media_source": source.value if source is not None else None,
            "media_id": str(data.get("media_id") or "").strip() or None,
        }

    def _portal_trending_candidate(
        self, raw: Any, default_type: Optional[MediaType] = None
    ) -> Optional[Dict[str, Any]]:
        """将 RecommendChain 返回的热门影视条目规整为门户 Candidate 结构。"""
        data = self._portal_dump(raw)
        if not isinstance(data, dict) or not data:
            return None
        title = str(data.get("title") or data.get("name") or "").strip()
        if not title:
            return None
        mtype = (
            self._media_type(data.get("type") or data.get("media_type"))
            or default_type
            or MediaType.UNKNOWN
        )
        source = self._media_source(
            data.get("media_source") or data.get("source")
        )
        media_id = str(data.get("media_id") or "").strip()
        if not media_id:
            if data.get("tmdb_id") not in (None, ""):
                media_id = str(data.get("tmdb_id")).strip()
                source = source or MediaSource.TMDB
            elif data.get("douban_id") not in (None, ""):
                media_id = str(data.get("douban_id")).strip()
                source = source or MediaSource.Douban
            elif data.get("id") not in (None, ""):
                media_id = str(data.get("id")).strip()
        if source is None:
            raw_source = str(data.get("source") or "").strip().lower()
            if "douban" in raw_source:
                source = MediaSource.Douban
            elif "tmdb" in raw_source or "themoviedb" in raw_source:
                source = MediaSource.TMDB
            elif media_id.isdigit():
                source = MediaSource.TMDB
        year = str(data.get("year") or "").strip()
        if not year:
            date_text = str(
                data.get("release_date") or data.get("first_air_date") or ""
            ).strip()
            if len(date_text) >= 4 and date_text[:4].isdigit():
                year = date_text[:4]
        poster = str(
            data.get("poster_path")
            or data.get("poster")
            or data.get("thumb_path")
            or ""
        ).strip()
        if poster and "/original/" in poster:
            poster = poster.replace("/original/", "/w500/")
        backdrop = str(
            data.get("backdrop_path") or data.get("backdrop") or ""
        ).strip()
        if backdrop and "/original/" in backdrop:
            backdrop = backdrop.replace("/original/", "/w1280/")
        number_of_seasons = data.get("number_of_seasons")
        try:
            number_of_seasons = int(number_of_seasons) if number_of_seasons else None
        except (TypeError, ValueError):
            number_of_seasons = None
        vote_raw = data.get("vote_average")
        if vote_raw is None:
            vote_raw = data.get("vote")
        try:
            vote = float(vote_raw) if vote_raw not in (None, "") else None
        except (TypeError, ValueError):
            vote = None
        return {
            "title": title,
            "year": year,
            "type": mtype.value if mtype is not None else "未知",
            "media_source": source.value if source is not None else "",
            "media_id": media_id,
            "number_of_seasons": number_of_seasons,
            "poster": self._portal_image_url(poster) if poster else None,
            "backdrop": self._portal_image_url(backdrop) if backdrop else None,
            "overview": str(data.get("overview") or "").strip(),
            "vote": vote,
        }

    def _fetch_portal_trending(
        self, category: str, page: int
    ) -> List[Dict[str, Any]]:
        """通过宿主 RecommendChain 拉取热门影视，TMDB 不可用时回退豆瓣源。"""
        plans: Dict[str, Tuple[Tuple[str, Optional[MediaType]], ...]] = {
            "all": (
                ("tmdb_trending", None),
                ("douban_movie_showing", MediaType.MOVIE),
                ("douban_tv_hot", MediaType.TV),
            ),
            "movie": (
                ("tmdb_movies", MediaType.MOVIE),
                ("douban_movie_hot", MediaType.MOVIE),
                ("douban_movie_showing", MediaType.MOVIE),
            ),
            "tv": (
                ("tmdb_tvs", MediaType.TV),
                ("douban_tv_hot", MediaType.TV),
            ),
            "showing": (
                ("douban_movie_showing", MediaType.MOVIE),
                ("douban_movie_hot", MediaType.MOVIE),
                ("tmdb_movies", MediaType.MOVIE),
            ),
        }
        steps = plans.get(category, plans["all"])
        chain = RecommendChain()
        items: List[Dict[str, Any]] = []
        seen: Set[Tuple[str, str]] = set()
        for method_name, default_type in steps:
            func = getattr(chain, method_name, None)
            if not callable(func):
                continue
            try:
                raw_list = func(page=page) or []
            except Exception as err:
                logger.warning(f"门户拉取热门影视失败：{method_name} {err}")
                raw_list = []
            added_this_step = 0
            for raw in raw_list:
                candidate = self._portal_trending_candidate(raw, default_type)
                if candidate is None:
                    continue
                key = (
                    (candidate["media_source"], candidate["media_id"])
                    if candidate["media_id"]
                    else (candidate["title"], candidate["year"])
                )
                if key in seen:
                    continue
                seen.add(key)
                items.append(candidate)
                added_this_step += 1
                if len(items) >= self.PORTAL_TRENDING_LIMIT:
                    return items
            # 主数据源已拿到有效结果时无需再叠加回退源
            if added_this_step > 0 and not (
                category == "all" and method_name == "douban_movie_showing"
            ):
                break
        return items

    async def api_portal_media_trending(self, request: Request) -> Response:
        """返回门户首页热门影视列表（流行趋势 / 热门电影 / 热门剧集 / 正在热映）。"""
        self._ensure_state()
        _session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        category = str(request.query_params.get("category") or "all").strip().lower()
        if category not in {"all", "movie", "tv", "showing"}:
            category = "all"
        try:
            page = int(request.query_params.get("page") or 1)
        except (TypeError, ValueError):
            page = 1
        page = max(1, min(page, 5))
        force = str(request.query_params.get("refresh") or "").strip() in {
            "1",
            "true",
            "yes",
        }
        cache_key = (category, page)
        now = time.time()
        if not hasattr(self, "_portal_trending_cache") or self._portal_trending_cache is None:
            self._portal_trending_cache = {}
        if not force:
            with self._lock:
                cached = self._portal_trending_cache.get(cache_key)
                if cached and now - cached[0] <= self.PORTAL_TRENDING_CACHE_TTL:
                    return self._portal_ok(
                        {"items": list(cached[1]), "category": category, "page": page}
                    )
        items = await asyncio.to_thread(self._fetch_portal_trending, category, page)
        if items:
            with self._lock:
                self._portal_trending_cache[cache_key] = (time.time(), list(items))
        return self._portal_ok({"items": items, "category": category, "page": page})

    async def api_portal_media_search(self, request: Request) -> Response:
        """搜索 MoviePilot 可订阅的媒体候选。"""
        self._ensure_state()
        _session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        body = await self._portal_read_json(request)
        keyword = str(body.get("keyword") or "").strip()
        if not keyword:
            return self._portal_error("请输入要搜索的片名", 400)
        if len(keyword) > 100:
            return self._portal_error("搜索关键词过长", 400)
        candidates = self._search_candidates(keyword)
        items = [
            self._portal_candidate_payload(candidate)
            for candidate in candidates
            if candidate
        ]
        return self._portal_ok({"items": items, "keyword": keyword})

    def _portal_candidate_payload(self, candidate: Dict[str, Any]) -> Dict[str, Any]:
        """将公众号搜索候选转换为门户可序列化结构。"""
        mtype = self._media_type(candidate.get("type"))
        source = self._media_source(candidate.get("media_source"))
        return {
            "title": str(candidate.get("title") or "").strip(),
            "year": str(candidate.get("year") or "").strip(),
            "type": mtype.value if mtype is not None else "未知",
            "media_source": source.value if source is not None else "",
            "media_id": str(candidate.get("media_id") or "").strip(),
            "number_of_seasons": candidate.get("number_of_seasons"),
            "poster": self._portal_image_url(candidate.get("poster")),
            "backdrop": self._portal_image_url(candidate.get("backdrop")),
            "overview": str(candidate.get("overview") or "").strip(),
            "vote": candidate.get("vote"),
        }

    async def api_portal_media_subscribe(self, request: Request) -> Response:
        """为当前门户用户添加 MoviePilot 订阅。"""
        self._ensure_state()
        _session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        body = await self._portal_read_json(request)
        candidate: Dict[str, Any] = {
            "title": str(body.get("title") or "").strip(),
            "year": str(body.get("year") or "").strip(),
            "type": body.get("type"),
            "media_source": body.get("media_source"),
            "media_id": str(body.get("media_id") or "").strip(),
        }
        mtype = self._media_type(candidate.get("type"))
        source = self._media_source(candidate.get("media_source"))
        if (
            not candidate["title"]
            or not candidate["media_id"]
            or mtype is None
            or source is None
        ):
            return self._portal_error("订阅信息不完整", 400)
        season: Optional[int] = None
        if mtype == MediaType.TV:
            raw_season = body.get("season", 1)
            try:
                season = int(raw_season if raw_season not in (None, "") else 1)
            except (TypeError, ValueError):
                return self._portal_error("季数无效", 400)
            if season < 1 or season > 99:
                return self._portal_error("季号超出范围，请使用 1-99 之间的季数", 400)
        message = self._add_subscription(candidate, season)
        added = message.startswith("已添加订阅")
        exists = message.startswith("订阅已存在")
        return self._portal_ok(
            {"added": added, "exists": exists, "message": message}
        )

    def _portal_emby_configs(self) -> List[Dict[str, str]]:
        """返回已启用的 Emby 媒体服务器配置，若无则回退到其他媒体服务器。"""
        try:
            configs = MediaServerHelper().get_configs() or {}
        except Exception as err:
            logger.warning(f"读取媒体服务器配置失败：{err}")
            return []
        emby: List[Dict[str, str]] = []
        fallback: List[Dict[str, str]] = []
        if isinstance(configs, dict):
            for key, conf in configs.items():
                name = str(getattr(conf, "name", None) or key or "").strip()
                if not name:
                    continue
                if not bool(getattr(conf, "enabled", False)):
                    continue
                stype = str(getattr(conf, "type", "") or "").strip().lower()
                if not stype or stype == "local":
                    continue
                item = {"name": name, "type": stype}
                fallback.append(item)
                if stype == "emby":
                    emby.append(item)
        return emby or fallback

    def _portal_emby_play_payload(
        self, item: Any, server: str = ""
    ) -> Dict[str, Any]:
        """将 MediaServerPlayItem 转换为门户媒体卡片。"""
        data = self._portal_dump(item)
        raw_type = self._enum_value(
            data.get("type") or data.get("media_type") or data.get("item_type")
        )
        mtype = self._media_type(raw_type)
        type_label = (
            mtype.value if mtype is not None else str(raw_type or "").strip()
        )
        return {
            "item_id": str(data.get("item_id") or data.get("id") or "").strip(),
            "server": str(data.get("server") or server or "").strip(),
            "title": str(data.get("title") or data.get("name") or "").strip(),
            "year": str(data.get("year") or "").strip(),
            "type": type_label,
            "item_type": str(data.get("item_type") or "").strip(),
            "image": self._portal_image_url(
                data.get("image")
                or data.get("poster")
                or data.get("thumb")
                or data.get("backdrop")
            ),
            "subtitle": str(data.get("subtitle") or "").strip(),
            "played": data.get("played"),
            "percent": data.get("percent"),
        }

    def _portal_emby_browse_payload(
        self, item: Any, server: str = ""
    ) -> Dict[str, Any]:
        """将 MediaServerBrowseItem 转换为门户媒体卡片。"""
        data = self._portal_dump(item)
        raw_type = self._enum_value(
            data.get("media_type") or data.get("type") or data.get("item_type")
        )
        mtype = self._media_type(raw_type)
        type_label = (
            mtype.value if mtype is not None else str(raw_type or "").strip()
        )
        return {
            "item_id": str(data.get("item_id") or data.get("id") or "").strip(),
            "server": str(data.get("server") or server or "").strip(),
            "title": str(data.get("title") or data.get("name") or "").strip(),
            "year": str(data.get("year") or "").strip(),
            "type": type_label,
            "item_type": str(data.get("item_type") or "").strip(),
            "image": self._portal_image_url(
                data.get("poster")
                or data.get("thumb")
                or data.get("image")
                or data.get("backdrop")
            ),
            "backdrop": self._portal_image_url(data.get("backdrop")),
            "overview": str(data.get("overview") or "").strip(),
            "subtitle": str(data.get("subtitle") or "").strip(),
            "rating": data.get("rating"),
            "child_count": data.get("child_count"),
            "played": data.get("played"),
            "played_percentage": data.get("played_percentage"),
            "series_name": str(data.get("series_name") or "").strip(),
            "season_number": data.get("season_number"),
            "episode_number": data.get("episode_number"),
        }

    async def api_portal_emby_libraries(self, request: Request) -> Response:
        """返回 Emby 服务器及媒体库列表。"""
        self._ensure_state()
        _session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        chain = MediaServerChain()
        servers: List[Dict[str, Any]] = []
        for config in self._portal_emby_configs():
            name = config["name"]
            try:
                libraries = chain.librarys(server=name) or []
            except Exception as err:
                logger.warning(f"门户读取媒体库失败：{name} {err}")
                libraries = []
            converted: List[Dict[str, Any]] = []
            for library in libraries:
                data = self._portal_dump(library)
                library_id = data.get("id")
                if library_id is None:
                    library_id = data.get("item_id")
                converted.append(
                    {
                        "server": str(data.get("server") or name).strip(),
                        "id": str(library_id or "").strip(),
                        "item_id": str(data.get("item_id") or library_id or "").strip(),
                        "name": str(data.get("name") or "未命名媒体库").strip(),
                        "type": str(
                            self._enum_value(data.get("type")) or ""
                        ).strip(),
                        "item_count": data.get("item_count"),
                        "image": self._portal_image_url(data.get("image")),
                    }
                )
            servers.append(
                {"name": name, "type": config["type"], "libraries": converted}
            )
        return self._portal_ok({"servers": servers})

    async def api_portal_emby_latest(self, request: Request) -> Response:
        """返回 Emby 最近入库条目。"""
        self._ensure_state()
        _session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        server_filter = str(request.query_params.get("server") or "").strip()
        try:
            count = int(request.query_params.get("count") or 24)
        except (TypeError, ValueError):
            count = 24
        count = max(1, min(count, 50))
        configs = [
            config
            for config in self._portal_emby_configs()
            if not server_filter or config["name"] == server_filter
        ]
        chain = MediaServerChain()
        items: List[Dict[str, Any]] = []
        for config in configs:
            name = config["name"]
            try:
                found = chain.latest(name, count=count) or []
            except Exception as err:
                logger.warning(f"门户读取最近入库失败：{name} {err}")
                found = []
            for item in found:
                items.append(self._portal_emby_play_payload(item, name))
        return self._portal_ok({"items": items})

    async def api_portal_emby_items(self, request: Request) -> Response:
        """分页浏览 Emby 指定媒体库条目。"""
        self._ensure_state()
        _session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        server = str(request.query_params.get("server") or "").strip()
        if not server:
            return self._portal_error("缺少媒体服务器参数", 400)
        library_id = str(request.query_params.get("library_id") or "").strip() or None
        item_type = str(request.query_params.get("item_type") or "").strip() or None
        keyword = str(request.query_params.get("keyword") or "").strip() or None
        try:
            start = max(0, int(request.query_params.get("start") or 0))
        except (TypeError, ValueError):
            start = 0
        try:
            limit = int(request.query_params.get("limit") or 30)
        except (TypeError, ValueError):
            limit = 30
        limit = max(1, min(limit, 60))
        try:
            page = MediaServerChain().browse_items(
                server=server,
                library_id=library_id,
                item_type=item_type,
                keyword=keyword,
                start_index=start,
                limit=limit,
            )
        except Exception as err:
            logger.warning(f"门户浏览媒体库失败：{server} {err}")
            return self._portal_error("读取媒体库条目失败，请稍后重试", 502)
        if page is None:
            return self._portal_ok(
                {
                    "items": [],
                    "total_count": 0,
                    "has_more": False,
                    "next_start_index": None,
                    "server": server,
                    "library_id": library_id,
                }
            )
        data = self._portal_dump(page)
        raw_items = getattr(page, "items", None)
        if raw_items is None:
            raw_items = data.get("items") if isinstance(data, dict) else []
        items = [
            self._portal_emby_browse_payload(item, server)
            for item in (raw_items or [])
        ]
        total = getattr(page, "total_count", None)
        if total is None:
            total = data.get("total_count", len(items))
        has_more = getattr(page, "has_more", None)
        if has_more is None:
            has_more = data.get("has_more", False)
        next_start = getattr(page, "next_start_index", None)
        if next_start is None:
            next_start = data.get("next_start_index")
        return self._portal_ok(
            {
                "items": items,
                "total_count": int(total or len(items)),
                "has_more": bool(has_more),
                "next_start_index": next_start,
                "server": server,
                "library_id": library_id,
            }
        )

    async def api_portal_emby_search(self, request: Request) -> Response:
        """在 Emby 已配置媒体服务器中搜索资源。"""
        self._ensure_state()
        _session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        keyword = str(request.query_params.get("keyword") or "").strip()
        if not keyword:
            return self._portal_ok({"items": [], "keyword": ""})
        if len(keyword) > 100:
            return self._portal_error("搜索关键词过长", 400)
        try:
            limit = int(request.query_params.get("limit") or 30)
        except (TypeError, ValueError):
            limit = 30
        limit = max(1, min(limit, 50))
        server = str(request.query_params.get("server") or "").strip() or None
        try:
            found = MediaServerChain().search_library(
                keyword=keyword, limit=limit, server=server
            )
        except Exception as err:
            logger.warning(f"门户搜索媒体库失败：{keyword} {err}")
            return self._portal_error("搜索媒体库失败，请稍后重试", 502)
        items = [
            self._portal_emby_play_payload(item, str(getattr(item, "server", "") or server or ""))
            for item in (found or [])
        ]
        return self._portal_ok({"items": items, "keyword": keyword})

    def _can_push(self) -> bool:
        """配置 AppID 与 AppSecret 后可主动发送客服消息。"""
        return bool(self._enabled and self._appid and self._appsecret)

    @staticmethod
    def _normalize_proxy(proxy: Any) -> Optional[str]:
        """规范化代理地址，兼容字符串、字典和未写协议的 host:port。"""
        if isinstance(proxy, dict):
            proxy = proxy.get("https") or proxy.get("http") or ""
        text = str(proxy or "").strip()
        if not text:
            return None
        if "://" not in text:
            text = "http://" + text
        return text

    def _wechat_proxy_url(self) -> Optional[str]:
        """返回公众号接口使用的代理地址，优先使用单独配置的代理。"""
        configured = self._normalize_proxy(getattr(self, "_wechat_proxy", ""))
        if configured:
            return configured
        if not getattr(self, "_wechat_use_system_proxy", False):
            return None
        try:
            from app.sdk.config import settings
        except Exception:
            return None
        return self._normalize_proxy(getattr(settings, "PROXY", None))

    def _wechat_request_kwargs(self) -> Dict[str, Any]:
        """构造公众号接口的 RequestUtils 代理参数。"""
        proxy = self._wechat_proxy_url()
        if not proxy:
            return {}
        return {"proxies": {"http": proxy, "https": proxy}}

    def _deliver_result(self, openid: str, text: str) -> bool:
        """异步结果通过客服消息推送，并始终保留给「结果」指令查询。"""
        self._remember_result(openid, text)
        if not self._can_push() or not openid or not text:
            return False
        return self._send_custom_message(openid, text)

    def _get_access_token(self) -> Optional[str]:
        """获取并缓存公众号接口 access_token。"""
        self._ensure_state()
        now = time.time()
        with self._token_lock:
            if (
                getattr(self, "_access_token", None)
                and now < float(getattr(self, "_access_token_expire_at", 0)) - 60
            ):
                return self._access_token
            url = (
                f"{self.WECHAT_API_BASE}/cgi-bin/token?"
                + urlencode({
                    "grant_type": "client_credential",
                    "appid": self._appid,
                    "secret": self._appsecret,
                })
            )
            response = RequestUtils(**self._wechat_request_kwargs()).get_res(url)
            if response is None or getattr(response, "status_code", 0) != 200:
                logger.warning("获取公众号 access_token 失败：未收到有效响应")
                return None
            try:
                payload = response.json()
            except Exception as err:
                logger.warning(f"获取公众号 access_token 失败：响应非 JSON（{err}）")
                return None
            if not isinstance(payload, dict):
                logger.warning("获取公众号 access_token 失败：响应格式异常")
                return None
            token = str(payload.get("access_token") or "").strip()
            if not token:
                logger.warning(
                    "获取公众号 access_token 失败："
                    f"errcode={payload.get('errcode')}，errmsg={payload.get('errmsg')}"
                )
                return None
            try:
                expires_in = int(payload.get("expires_in") or 7200)
            except (TypeError, ValueError):
                expires_in = 7200
            self._access_token = token
            self._access_token_expire_at = time.time() + max(60, expires_in)
            return token

    def _clear_access_token(self) -> None:
        """清除已缓存的 access_token。"""
        with self._token_lock:
            self._access_token = None
            self._access_token_expire_at = 0.0

    def _send_custom_message(self, openid: str, text: str) -> bool:
        """调用微信公众号客服消息接口发送文本结果。"""
        if not self._can_push():
            return False
        token = self._get_access_token()
        if not token:
            return False
        payload = {
            "touser": openid,
            "msgtype": "text",
            "text": {"content": truncate_utf8(text, self.REPLY_MAX_BYTES)},
        }
        for attempt in range(2):
            url = (
                f"{self.WECHAT_API_BASE}/cgi-bin/message/custom/send?"
                f"access_token={quote(token, safe='')}"
            )
            response = RequestUtils(
                content_type="application/json",
                **self._wechat_request_kwargs(),
            ).post_res(
                url,
                json=payload,
                allow_redirects=False,
            )
            if response is None or getattr(response, "status_code", 0) != 200:
                logger.warning("发送公众号客服消息失败：未收到有效响应")
                return False
            try:
                result = response.json()
            except Exception as err:
                logger.warning(f"发送公众号客服消息失败：响应非 JSON（{err}）")
                return False
            if not isinstance(result, dict):
                logger.warning("发送公众号客服消息失败：响应格式异常")
                return False
            try:
                errcode = int(result.get("errcode", 0) or 0)
            except (TypeError, ValueError):
                errcode = -1
            if errcode == 0:
                logger.info("公众号客服消息发送成功")
                return True
            if errcode in (40001, 40014, 42001) and attempt == 0:
                self._clear_access_token()
                token = self._get_access_token()
                if not token:
                    return False
                continue
            detail = ""
            if errcode == 48001:
                detail = "（当前公众号没有客服消息接口权限，需要认证服务号或测试号）"
            logger.warning(
                "发送公众号客服消息失败："
                f"errcode={errcode}，errmsg={result.get('errmsg')}{detail}"
            )
            return False
        return False
