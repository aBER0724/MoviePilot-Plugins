"""微信公众号订阅插件。

通过微信公众号服务器回调接收粉丝消息，发送「搜 片名」即可搜索并添加 MoviePilot 订阅。
"""

from __future__ import annotations

import asyncio
import base64
import calendar
import hashlib
import hmac
import json
import re
import secrets
import threading
import time
from collections import OrderedDict
from concurrent.futures import Future, ThreadPoolExecutor
from datetime import date, datetime, timedelta
from enum import Enum
from typing import Any, Dict, List, Optional, Set, Tuple
from urllib.parse import parse_qs, quote, urlencode, urlparse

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
from app.sdk.queries import list_subscription_history, list_subscriptions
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
    plugin_version = "1.0.19"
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
    INVITE_CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
    INVITE_CODE_LENGTH = 10
    INVITE_CODE_MAX_BATCH = 20
    INVITE_CODE_MAX_STORED = 500
    DIRECT_EMBY_USER_MIN_LEN = 2
    DIRECT_EMBY_USER_MAX_LEN = 32
    DIRECT_EMBY_PASS_MIN_LEN = 6
    DIRECT_EMBY_PASS_MAX_LEN = 64
    REPLY_MAX_BYTES = REPLY_MAX_BYTES
    PORTAL_BIND_TTL = 300.0
    PORTAL_SESSION_TTL = 30 * 24 * 3600.0
    PORTAL_LOGIN_FAILURE_LIMIT = 10
    PORTAL_LOGIN_FAILURE_WINDOW = 600.0
    PORTAL_PAGE_SIZE = 100
    PORTAL_MAX_SESSIONS = 300
    PORTAL_TRENDING_CACHE_TTL = 600.0
    PORTAL_TRENDING_LIMIT = 24
    PORTAL_CALENDAR_CACHE_TTL = 900.0
    PORTAL_DETAIL_CACHE_TTL = 600.0
    PORTAL_IMAGE_CACHE_TTL = 3600.0
    PORTAL_IMAGE_CACHE_MAX_ITEMS = 256
    PORTAL_IMAGE_CACHE_MAX_BYTES = 24 * 1024 * 1024
    PORTAL_EMBY_CONFIG_CACHE_TTL = 60.0
    PORTAL_EMBY_AVATAR_CACHE_TTL = 300.0
    USER_SUBSCRIPTIONS_MAX_PER_USER = 500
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
    _emby_register_invite_codes: Tuple[str, ...] = ()
    _emby_register_server: str = ""
    _emby_register_template_user: str = ""
    _emby_public_url: str = ""
    _portal_admin_openids: Set[str] = set()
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
        self._invite_codes_in_flight: Set[str] = set()
        self._portal_bind_codes: Dict[str, Dict[str, Any]] = {}
        self._portal_login_failures: Dict[str, List[float]] = {}
        self._portal_secret_cache: Optional[str] = None
        self._portal_trending_cache: Dict[
            Tuple[str, int], Tuple[float, List[Dict[str, Any]]]
        ] = {}
        self._portal_calendar_cache: Dict[str, Tuple[float, Dict[str, Any]]] = {}
        self._portal_calendar_ep_cache: Dict[Tuple[Any, ...], Tuple[float, List[Dict[str, Any]]]] = {}
        self._portal_calendar_movie_cache: Dict[Tuple[Any, ...], Tuple[float, str]] = {}
        self._portal_detail_cache: Dict[
            Tuple[str, str, str, int], Tuple[float, Dict[str, Any]]
        ] = {}
        self._portal_image_cache: "OrderedDict[str, Tuple[float, bytes, str]]" = (
            OrderedDict()
        )
        self._portal_image_cache_bytes: int = 0
        self._portal_emby_config_cache: Optional[Tuple[float, Dict[str, Any]]] = None
        self._portal_emby_avatar_cache: Dict[str, Tuple[float, Dict[str, str]]] = {}
        self._portal_admin_cache: Dict[str, Tuple[float, bool]] = {}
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
            or not hasattr(self, "_invite_codes_in_flight")
            or not hasattr(self, "_portal_admin_cache")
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
        self._emby_register_invite_codes = self._parse_invite_codes(
            config.get("emby_register_invite_codes")
        )
        self._emby_register_server = str(
            config.get("emby_register_server") or ""
        ).strip()
        self._emby_register_template_user = str(
            config.get("emby_register_template_user") or ""
        ).strip()
        self._emby_public_url = self._strip_url(config.get("emby_public_url"))
        self._portal_admin_openids = self._parse_openids(config.get("portal_admin_openids"))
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
            self._invite_codes_in_flight.clear()
            self._emby_linked_openids = None
            if hasattr(self, "_portal_image_cache") and self._portal_image_cache:
                self._portal_image_cache.clear()
                self._portal_image_cache_bytes = 0
            self._portal_emby_config_cache = None
            if hasattr(self, "_portal_emby_avatar_cache") and self._portal_emby_avatar_cache:
                self._portal_emby_avatar_cache.clear()
        self._sync_config_register_invites(self._emby_register_invite_codes)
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
                                        "component": "VTextarea",
                                        "props": {
                                            "model": "emby_register_invite_codes",
                                            "label": "小程序直连 Emby 一次性邀请码（可选）",
                                            "rows": 3,
                                            "placeholder": "每行一个邀请码（4-64 位字母/数字），也可在插件详情页一键生成",
                                            "hint": "用于小程序登录页/「我的」页直连 Emby 注册，每个邀请码仅限使用 1 次，用过即失效；重新保存配置不会重置已使用的邀请码",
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
                                "props": {"cols": 12, "md": 4},
                                "content": [
                                    {
                                        "component": "VTextField",
                                        "props": {
                                            "model": "emby_register_server",
                                            "label": "直连注册目标 Emby 服务器（可选）",
                                            "placeholder": "留空默认第一个已启用 Emby",
                                            "hint": "填写 MoviePilot 媒体服务器中已配置的 Emby 名称",
                                            "persistent-hint": True,
                                        },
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
                                            "model": "emby_register_template_user",
                                            "label": "直连注册权限模板用户（可选）",
                                            "placeholder": "留空使用安全默认权限",
                                            "hint": "填写一个已有 Emby 用户名，新账号自动复制其媒体库与播放权限并强制关闭管理员及删库权限",
                                            "persistent-hint": True,
                                        },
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
                                            "model": "emby_public_url",
                                            "label": "Emby 客户端访问地址（可选）",
                                            "placeholder": "https://emby.example.com",
                                            "hint": "注册成功后在小程序展示并支持一键复制，方便用户登录 Emby 客户端",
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
                                        "component": "VTextField",
                                        "props": {
                                            "model": "portal_admin_openids",
                                            "label": "小程序管理中心管理员 OpenID（可选）",
                                            "placeholder": "留空则自动识别绑定了 Emby 管理员账号的用户",
                                            "hint": "绑定了 Emby 管理员账号的用户默认拥有小程序「管理中心」权限；如需为未绑定 Emby 管理员的公众号 OpenID 额外授权，可在此填写（逗号或换行分隔）",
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
                                                "1）公众号 /emby 走 Wizarr 邀请链接：配置 Wizarr 与 Emby 注册认证码后，关注者发送 /emby 并输入认证码即可获取限 1 人使用的注册链接。\n"
                                                "2）小程序直连 Emby 注册：在上方填写或在插件详情页一键生成一次性邀请码后，新用户可在小程序登录页凭邀请码直接创建 Emby 账号并自动绑定当前微信登录，已登录未绑定 Emby 的用户也可在「我的」页凭邀请码注册；每个邀请码仅限使用 1 次，Emby 账号被删除或禁用后自动收回权限。"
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
            "emby_register_invite_codes": "",
            "emby_register_server": "",
            "emby_register_template_user": "",
            "emby_public_url": "",
            "portal_admin_openids": "",
            "emby_notify": True,
            "emby_notify_openid": "",
            "emby_auto_authorize": True,
            "welcome_reply": "",
        }

    def get_page(self) -> Optional[List[Dict[str, Any]]]:
        """返回插件详情页中的公众号配置说明与一次性邀请码管理。"""
        self._ensure_state()
        invites = self._load_register_invites()
        unused_items = [
            item
            for item in invites.values()
            if str(item.get("status") or "") == "unused"
        ]
        used_items = [
            item
            for item in invites.values()
            if str(item.get("status") or "") != "unused"
        ]
        unused_items.sort(key=lambda item: int(item.get("created_at") or 0), reverse=True)
        used_items.sort(key=lambda item: int(item.get("used_at") or 0), reverse=True)
        ordered = (unused_items + used_items)[:30]
        rows: List[Dict[str, Any]] = []
        for item in ordered:
            code = str(item.get("code") or "")
            is_unused = str(item.get("status") or "") == "unused"
            ts = int(item.get("created_at") or 0) if is_unused else int(item.get("used_at") or 0)
            time_text = (
                datetime.fromtimestamp(ts).strftime("%Y-%m-%d %H:%M")
                if ts > 0
                else "-"
            )
            used_by = str(item.get("used_by") or "-") if not is_unused else "-"
            server = str(item.get("server") or "-") if not is_unused else "-"
            rows.append(
                {
                    "component": "tr",
                    "content": [
                        {"component": "td", "text": code},
                        {"component": "td", "text": "未使用" if is_unused else "已使用"},
                        {"component": "td", "text": used_by},
                        {"component": "td", "text": server},
                        {"component": "td", "text": time_text},
                    ],
                }
            )
        page: List[Dict[str, Any]] = [
            {
                "component": "VAlert",
                "props": {
                    "type": "info",
                    "variant": "tonal",
                    "text": (
                        "公众号服务器地址填 https://你的MoviePilot地址/api/v1/plugin/"
                        "WechatSubscribe/callback，消息加解密方式选「明文模式」。"
                        "向公众号发送「搜 片名」即可搜索并添加订阅；发送 /emby 并输入认证码获取 Wizarr 注册链接；"
                        "小程序端可直接凭下方一次性邀请码直连 Emby 注册并自动登录（每个邀请码仅限使用 1 次）。"
                    ),
                },
            },
            {
                "component": "VRow",
                "content": [
                    {
                        "component": "VCol",
                        "props": {"cols": 12, "md": 3},
                        "content": [
                            {
                                "component": "VBtn",
                                "props": {
                                    "color": "primary",
                                    "variant": "tonal",
                                    "block": True,
                                    "prepend-icon": "mdi-ticket-confirmation-outline",
                                },
                                "text": "生成 1 个邀请码",
                                "events": {
                                    "click": {
                                        "api": f"plugin/{self.__class__.__name__}/invite/create",
                                        "method": "post",
                                        "params": {"count": 1},
                                    }
                                },
                            }
                        ],
                    },
                    {
                        "component": "VCol",
                        "props": {"cols": 12, "md": 3},
                        "content": [
                            {
                                "component": "VBtn",
                                "props": {
                                    "color": "primary",
                                    "variant": "outlined",
                                    "block": True,
                                    "prepend-icon": "mdi-ticket-plus-outline",
                                },
                                "text": "生成 5 个邀请码",
                                "events": {
                                    "click": {
                                        "api": f"plugin/{self.__class__.__name__}/invite/create",
                                        "method": "post",
                                        "params": {"count": 5},
                                    }
                                },
                            }
                        ],
                    },
                    {
                        "component": "VCol",
                        "props": {"cols": 12, "md": 3},
                        "content": [
                            {
                                "component": "VBtn",
                                "props": {
                                    "color": "warning",
                                    "variant": "tonal",
                                    "block": True,
                                    "prepend-icon": "mdi-broom",
                                },
                                "text": "清理已用邀请码",
                                "events": {
                                    "click": {
                                        "api": f"plugin/{self.__class__.__name__}/invite/delete",
                                        "method": "post",
                                        "params": {"clear_used": True},
                                    }
                                },
                            }
                        ],
                    },
                    {
                        "component": "VCol",
                        "props": {"cols": 12, "md": 3},
                        "content": [
                            {
                                "component": "VBtn",
                                "props": {
                                    "color": "secondary",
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
                    },
                ],
            },
            {
                "component": "VAlert",
                "props": {
                    "type": "success" if unused_items else "warning",
                    "variant": "tonal",
                    "text": (
                        f"当前一次性邀请码：未使用 {len(unused_items)} 个，已使用 {len(used_items)} 个。"
                        "点击上方「生成邀请码」后会返回新邀请码，刷新本页即可在下表查看最新列表。"
                    ),
                },
            },
        ]
        if rows:
            page.append(
                {
                    "component": "VTable",
                    "props": {"hover": True},
                    "content": [
                        {
                            "component": "thead",
                            "content": [
                                {
                                    "component": "tr",
                                    "content": [
                                        {"component": "th", "text": "邀请码"},
                                        {"component": "th", "text": "状态"},
                                        {"component": "th", "text": "注册用户"},
                                        {"component": "th", "text": "服务器"},
                                        {"component": "th", "text": "创建/使用时间"},
                                    ],
                                }
                            ],
                        },
                        {"component": "tbody", "content": rows},
                    ],
                }
            )
        return page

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
            {
                "path": "/invite/create",
                "endpoint": self.api_invite_create,
                "methods": ["POST"],
                "auth": "bear",
                "summary": "生成一次性 Emby 注册邀请码",
                "description": "生成 1 到 20 个限单次使用的小程序直连 Emby 注册邀请码",
            },
            {
                "path": "/invite/delete",
                "endpoint": self.api_invite_delete,
                "methods": ["POST"],
                "auth": "bear",
                "summary": "删除或清理 Emby 注册邀请码",
                "description": "按邀请码删除单个未使用邀请码，或清理所有已使用记录",
            },
            self._portal_api("/portal/api/login", "POST", self.api_portal_login, "门户绑定码登录"),
            self._portal_api("/portal/api/wechat/login", "POST", self.api_portal_wechat_login, "小程序微信登录与首次关联"),
            self._portal_api("/portal/api/emby/register", "POST", self.api_portal_emby_register, "小程序凭邀请码直连注册 Emby 并微信登录"),
            self._portal_api("/portal/api/wechat/unlink", "POST", self.api_portal_wechat_unlink, "解除小程序微信关联"),
            self._portal_api("/portal/api/logout", "POST", self.api_portal_logout, "门户退出登录"),
            self._portal_api("/portal/api/me", "GET", self.api_portal_me, "门户当前登录用户"),
            self._portal_api("/portal/api/me/emby/bind", "POST", self.api_portal_emby_bind, "门户验证并绑定 Emby 账号"),
            self._portal_api("/portal/api/me/emby/register", "POST", self.api_portal_me_emby_register, "已登录用户凭邀请码直连注册 Emby"),
            self._portal_api("/portal/api/me/emby/unbind", "POST", self.api_portal_emby_unbind, "门户解除 Emby 账号绑定"),
            self._portal_api("/portal/api/admin/users", "GET", self.api_portal_admin_users, "小程序管理中心用户列表"),
            self._portal_api("/portal/api/admin/users/toggle", "POST", self.api_portal_admin_user_toggle, "小程序管理中心启用或禁用用户"),
            self._portal_api("/portal/api/admin/users/password", "POST", self.api_portal_admin_user_password, "小程序管理中心重置用户密码"),
            self._portal_api("/portal/api/admin/users/delete", "POST", self.api_portal_admin_user_delete, "小程序管理中心删除 Emby 用户"),
            self._portal_api("/portal/api/admin/users/unlink", "POST", self.api_portal_admin_user_unlink, "小程序管理中心解绑微信并踢下线"),
            self._portal_api("/portal/api/admin/users/bind", "POST", self.api_portal_admin_user_bind, "小程序管理中心按公众号 OpenID 绑定 Emby 用户"),
            self._portal_api("/portal/api/admin/invites", "GET", self.api_portal_admin_invites, "小程序管理中心一次性邀请码列表"),
            self._portal_api("/portal/api/admin/invites/create", "POST", self.api_portal_admin_invites_create, "小程序管理中心生成一次性邀请码"),
            self._portal_api("/portal/api/admin/invites/delete", "POST", self.api_portal_admin_invites_delete, "小程序管理中心删除或清理邀请码"),
            self._portal_api("/portal/api/subscriptions", "GET", self.api_portal_subscriptions, "门户订阅列表"),
            self._portal_api("/portal/api/subscriptions/history", "GET", self.api_portal_subscription_history, "门户已入库订阅历史"),
            self._portal_api("/portal/api/media/trending", "GET", self.api_portal_media_trending, "门户热门影视"),
            self._portal_api("/portal/api/media/calendar", "GET", self.api_portal_media_calendar, "门户追剧日历"),
            self._portal_api("/portal/api/media/detail", "GET", self.api_portal_media_detail, "门户影视详情"),
            self._portal_api("/portal/api/media/search", "POST", self.api_portal_media_search, "门户媒体搜索"),
            self._portal_api("/portal/api/media/subscribe", "POST", self.api_portal_media_subscribe, "门户添加订阅"),
            self._portal_api("/portal/api/media/unsubscribe", "POST", self.api_portal_media_unsubscribe, "门户移出个人订阅"),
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

    def api_invite_create(self, count: int = 1) -> Dict[str, Any]:
        """生成一次性小程序直连 Emby 注册邀请码（1-20 个）。"""
        self._ensure_state()
        if not self._enabled:
            return {"success": False, "message": "插件未启用，请先保存并启用插件"}
        try:
            parsed_count = int(count)
        except (TypeError, ValueError):
            parsed_count = 1
        parsed_count = max(1, min(self.INVITE_CODE_MAX_BATCH, parsed_count))
        codes = self._create_register_invites(parsed_count)
        joined = "、".join(codes)
        message = (
            f"已生成 {len(codes)} 个一次性邀请码（每个限用 1 次）：{joined}"
            if len(codes) > 1
            else f"已生成一次性邀请码（限用 1 次）：{joined}"
        )
        logger.info(f"管理员生成了 {len(codes)} 个直连 Emby 一次性邀请码")
        return {"success": True, "message": message, "data": {"codes": codes}}

    def api_invite_delete(
        self, code: str = "", clear_used: bool = False
    ) -> Dict[str, Any]:
        """删除单个未使用邀请码，或清理全部已使用邀请码记录。"""
        self._ensure_state()
        with self._lock:
            invites = self._load_register_invites()
            if clear_used:
                before = len(invites)
                remaining = {
                    key: item
                    for key, item in invites.items()
                    if str(item.get("status") or "") == "unused"
                }
                removed = before - len(remaining)
                if removed > 0:
                    self._save_register_invites(remaining)
                return {
                    "success": True,
                    "message": (
                        f"已清理 {removed} 条已使用邀请码记录"
                        if removed > 0
                        else "当前没有可清理的已使用邀请码"
                    ),
                    "data": {"removed": removed},
                }
            normalized = self._normalize_invite_code(code)
            if not normalized:
                return {"success": False, "message": "请提供有效的邀请码"}
            entry = invites.get(normalized)
            if not isinstance(entry, dict):
                return {"success": False, "message": f"未找到邀请码 {normalized}"}
            if str(entry.get("status") or "") != "unused":
                return {"success": False, "message": "已使用的邀请码请通过「清理已用邀请码」删除"}
            invites.pop(normalized, None)
            self._save_register_invites(invites)
            return {"success": True, "message": f"已删除未使用邀请码 {normalized}"}

    @staticmethod
    def _normalize_invite_code(raw: Any) -> str:
        """规范化一次性邀请码（去空白并转大写，限制 4-64 位字母数字横线下划线）。"""
        text = str(raw or "").strip().upper()
        if not text or not re.fullmatch(r"[A-Z0-9_-]{4,64}", text):
            return ""
        return text

    @classmethod
    def _parse_invite_codes(cls, raw: Any) -> Tuple[str, ...]:
        """解析插件配置中填写的一次性邀请码列表。"""
        if not raw:
            return ()
        parts = re.split(r"[\s,;，；]+", str(raw))
        seen: Set[str] = set()
        result: List[str] = []
        for part in parts:
            code = cls._normalize_invite_code(part)
            if code and code not in seen:
                seen.add(code)
                result.append(code)
        return tuple(result)

    def _load_register_invites(self) -> Dict[str, Dict[str, Any]]:
        """读取持久化的一次性邀请码记录。"""
        try:
            stored = self.get_data("emby_register_invites")
        except Exception as err:
            logger.warning(f"读取直连 Emby 邀请码失败：{err}")
            return {}
        if not isinstance(stored, dict):
            return {}
        result: Dict[str, Dict[str, Any]] = {}
        for key, item in stored.items():
            if not isinstance(item, dict):
                continue
            code = self._normalize_invite_code(item.get("code") or key)
            if not code:
                continue
            entry = dict(item)
            entry["code"] = code
            entry["status"] = "unused" if str(entry.get("status") or "") == "unused" else "used"
            result[code] = entry
        return result

    def _save_register_invites(self, invites: Dict[str, Dict[str, Any]]) -> None:
        """持久化一次性邀请码，超出上限时优先裁剪最旧的已使用记录。"""
        trimmed = dict(invites)
        if len(trimmed) > self.INVITE_CODE_MAX_STORED:
            used_keys = sorted(
                (
                    key
                    for key, item in trimmed.items()
                    if str(item.get("status") or "") != "unused"
                ),
                key=lambda key: int(trimmed[key].get("used_at") or trimmed[key].get("created_at") or 0),
            )
            for key in used_keys:
                if len(trimmed) <= self.INVITE_CODE_MAX_STORED:
                    break
                trimmed.pop(key, None)
        try:
            self.save_data("emby_register_invites", trimmed)
        except Exception as err:
            logger.warning(f"保存直连 Emby 邀请码失败：{err}")

    def _sync_config_register_invites(self, codes: Tuple[str, ...]) -> None:
        """把配置里新填入的邀请码合并到持久化存储，绝不重置已使用的码。"""
        if not codes:
            return
        with self._lock:
            invites = self._load_register_invites()
            now = int(time.time())
            changed = False
            for code in codes:
                if code not in invites:
                    invites[code] = {
                        "code": code,
                        "status": "unused",
                        "source": "config",
                        "created_at": now,
                        "used_at": 0,
                        "used_by": "",
                        "server": "",
                        "openid": "",
                    }
                    changed = True
            if changed:
                self._save_register_invites(invites)

    def _create_register_invites(self, count: int = 1) -> List[str]:
        """生成指定数量的高熵一次性邀请码并持久化。"""
        with self._lock:
            invites = self._load_register_invites()
            now = int(time.time())
            created: List[str] = []
            for _ in range(count):
                code = ""
                for _attempt in range(32):
                    candidate = "".join(
                        secrets.choice(self.INVITE_CODE_ALPHABET)
                        for _ in range(self.INVITE_CODE_LENGTH)
                    )
                    if candidate not in invites and candidate not in self._invite_codes_in_flight:
                        code = candidate
                        break
                if not code:
                    continue
                invites[code] = {
                    "code": code,
                    "status": "unused",
                    "source": "generated",
                    "created_at": now,
                    "used_at": 0,
                    "used_by": "",
                    "server": "",
                    "openid": "",
                }
                created.append(code)
            if created:
                self._save_register_invites(invites)
            return created

    def _reserve_register_invite(self, raw_code: Any) -> Tuple[Optional[str], Optional[str]]:
        """在锁内校验并临时占用一次性邀请码，防止并发请求重复核销。"""
        normalized = self._normalize_invite_code(raw_code)
        if not normalized:
            return None, "请输入有效的邀请码"
        with self._lock:
            invites = self._load_register_invites()
            entry = invites.get(normalized)
            if not isinstance(entry, dict) or str(entry.get("status") or "") != "unused":
                return None, "邀请码无效或已被使用"
            if normalized in self._invite_codes_in_flight:
                return None, "该邀请码正在使用中，请勿重复提交"
            self._invite_codes_in_flight.add(normalized)
            return normalized, None

    def _release_register_invite(self, code: str) -> None:
        """注册未成功时释放临时占用的邀请码，避免误作废。"""
        if not code:
            return
        with self._lock:
            self._invite_codes_in_flight.discard(code)

    def _consume_register_invite(
        self, code: str, *, username: str, server: str, openid: str
    ) -> None:
        """Emby 创建成功后永久核销该一次性邀请码。"""
        if not code:
            return
        with self._lock:
            self._invite_codes_in_flight.discard(code)
            invites = self._load_register_invites()
            entry = dict(invites.get(code) or {"code": code, "created_at": int(time.time())})
            entry["code"] = code
            entry["status"] = "used"
            entry["used_at"] = int(time.time())
            entry["used_by"] = username
            entry["server"] = server
            entry["openid"] = openid
            invites[code] = entry
            self._save_register_invites(invites)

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
                "job": lambda openid=openid, candidate=candidate, season=season: self._add_subscription(
                    candidate,
                    season,
                    openid=openid,
                    username=self._subscription_username_for_openid(openid),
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
            return self._add_subscription(
                candidates[0],
                season,
                openid=openid,
                username=self._subscription_username_for_openid(openid),
            )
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

    def _subscription_username_for_openid(self, openid: str) -> str:
        """返回写入 MoviePilot 订阅记录的用户名，优先使用关联的 Emby 用户名。"""
        if not openid:
            return self.USERNAME
        identity = self._get_emby_identity(openid)
        if isinstance(identity, dict):
            name = str(identity.get("username") or "").strip()
            if name and name != "已授权用户":
                return name
        return self.USERNAME

    @staticmethod
    def _normalize_sub_mtype(raw: Any) -> str:
        """将影视类型规整为 tv / movie / 小写字符串，用于跨来源匹配。"""
        if isinstance(raw, MediaType):
            if raw == MediaType.TV:
                return "tv"
            if raw == MediaType.MOVIE:
                return "movie"
            return str(raw.value).strip().lower()
        text = str(raw or "").strip().lower()
        if text in {"电视剧", "tv", "series"}:
            return "tv"
        if text in {"电影", "movie"}:
            return "movie"
        return text

    def _user_subscription_key(
        self,
        mtype: Any,
        media_source: Any,
        media_id: Any,
        season: Optional[int],
    ) -> str:
        """构造用户个人订阅条目的规范键。"""
        mtype_norm = self._normalize_sub_mtype(mtype)
        source_obj = self._media_source(media_source)
        source_norm = (
            source_obj.value.lower()
            if source_obj is not None
            else str(self._enum_value(media_source) or "").strip().lower()
        )
        mid = str(media_id or "").strip()
        season_norm = ""
        if mtype_norm == "tv":
            try:
                snum = int(season) if season not in (None, "") else 1
            except (TypeError, ValueError):
                snum = 1
            season_norm = str(max(1, snum))
        return f"{mtype_norm}|{source_norm}|{mid}|{season_norm}"

    def _load_user_subscriptions_store(self) -> Dict[str, Dict[str, Dict[str, Any]]]:
        """读取插件持久化的用户个人订阅关系表。"""
        try:
            stored = self.get_data("user_subscriptions")
        except Exception as err:
            logger.warning(f"读取用户订阅关系表失败：{err}")
            return {}
        if not isinstance(stored, dict):
            return {}
        result: Dict[str, Dict[str, Dict[str, Any]]] = {}
        for uid, entries in stored.items():
            uid_text = str(uid or "").strip()
            if not uid_text or not isinstance(entries, dict):
                continue
            cleaned: Dict[str, Dict[str, Any]] = {}
            for key, entry in entries.items():
                if isinstance(entry, dict):
                    cleaned[str(key)] = dict(entry)
            result[uid_text] = cleaned
        return result

    def _save_user_subscriptions_store(
        self, store: Dict[str, Dict[str, Dict[str, Any]]]
    ) -> None:
        """持久化用户个人订阅关系表。"""
        try:
            self.save_data("user_subscriptions", store)
        except Exception as err:
            logger.warning(f"保存用户订阅关系表失败：{err}")

    def _user_subscription_entries(self, openid: str) -> Dict[str, Dict[str, Any]]:
        """返回指定用户（openid）已关注/订阅的条目映射。"""
        uid = str(openid or "").strip()
        if not uid:
            return {}
        with self._lock:
            store = self._load_user_subscriptions_store()
            return dict(store.get(uid) or {})

    def _match_user_subscription(
        self,
        entries: Dict[str, Dict[str, Any]],
        *,
        mtype: Any,
        media_source: Any,
        media_id: Any,
        season: Optional[int],
        sub_id: Any = None,
        title: str = "",
    ) -> Optional[Dict[str, Any]]:
        """判断一条影视/订阅快照是否命中用户的个人订阅关系表。"""
        if not entries:
            return None
        key = self._user_subscription_key(mtype, media_source, media_id, season)
        if key in entries:
            return entries[key]
        mtype_norm = self._normalize_sub_mtype(mtype)
        mid = str(media_id or "").strip()
        season_norm: Optional[int] = None
        if mtype_norm == "tv":
            try:
                season_norm = int(season) if season not in (None, "") else 1
            except (TypeError, ValueError):
                season_norm = 1
        title_norm = str(title or "").strip().lower()
        sub_id_str = str(sub_id).strip() if sub_id not in (None, "") else ""
        for entry in entries.values():
            entry_mtype = self._normalize_sub_mtype(entry.get("type"))
            if mtype_norm and entry_mtype and entry_mtype != mtype_norm:
                continue
            entry_season: Optional[int] = None
            if entry_mtype == "tv":
                try:
                    entry_season = (
                        int(entry.get("season"))
                        if entry.get("season") not in (None, "")
                        else 1
                    )
                except (TypeError, ValueError):
                    entry_season = 1
            if mtype_norm == "tv" and season_norm is not None and entry_season is not None:
                if entry_season != season_norm:
                    continue
            entry_mid = str(entry.get("media_id") or "").strip()
            if mid and entry_mid and mid == entry_mid:
                return entry
            entry_sid = (
                str(entry.get("sub_id")).strip()
                if entry.get("sub_id") not in (None, "")
                else ""
            )
            if sub_id_str and entry_sid and sub_id_str == entry_sid:
                return entry
            if not mid and title_norm:
                entry_title = str(entry.get("title") or "").strip().lower()
                if entry_title and entry_title == title_norm:
                    return entry
        return None

    def _is_user_subscribed(
        self,
        openid: str,
        *,
        mtype: Any,
        media_source: Any,
        media_id: Any,
        season: Optional[int],
        sub_id: Any = None,
        title: str = "",
    ) -> bool:
        """检查当前用户是否已将该影视加入个人订阅。"""
        entries = self._user_subscription_entries(openid)
        return (
            self._match_user_subscription(
                entries,
                mtype=mtype,
                media_source=media_source,
                media_id=media_id,
                season=season,
                sub_id=sub_id,
                title=title,
            )
            is not None
        )

    def _record_user_subscription(
        self,
        openid: str,
        candidate: Dict[str, Any],
        season: Optional[int],
        sub_id: Any = None,
    ) -> bool:
        """将订阅条目登记到用户的个人订阅表；返回是否为该用户首次加入。"""
        uid = str(openid or "").strip()
        if not uid:
            return False
        mtype = self._media_type(candidate.get("type"))
        source = self._media_source(candidate.get("media_source"))
        media_id = str(candidate.get("media_id") or "").strip()
        title = str(candidate.get("title") or "").strip()
        if not media_id and not title:
            return False
        effective_season = season if mtype == MediaType.TV else None
        if mtype == MediaType.TV and not effective_season:
            effective_season = 1
        key = self._user_subscription_key(mtype, source, media_id, effective_season)
        now = int(time.time())
        with self._lock:
            store = self._load_user_subscriptions_store()
            user_map = dict(store.get(uid) or {})
            existing = user_map.get(key)
            if existing is None:
                matched = self._match_user_subscription(
                    user_map,
                    mtype=mtype,
                    media_source=source,
                    media_id=media_id,
                    season=effective_season,
                    sub_id=sub_id,
                    title=title,
                )
                if matched is not None:
                    existing = matched
                    matched_key = str(matched.get("key") or "")
                    if matched_key and matched_key in user_map:
                        key = matched_key
            newly_recorded = existing is None
            record: Dict[str, Any] = dict(existing) if isinstance(existing, dict) else {}
            record.update(
                {
                    "key": key,
                    "media_source": source.value if source is not None else record.get("media_source", ""),
                    "media_id": media_id or record.get("media_id", ""),
                    "type": mtype.value if mtype is not None else record.get("type", ""),
                    "season": effective_season,
                    "title": title or record.get("title", ""),
                    "year": str(candidate.get("year") or record.get("year") or "").strip(),
                    "sub_id": sub_id if sub_id not in (None, "") else record.get("sub_id"),
                    "created_at": int(record.get("created_at") or now),
                    "updated_at": now,
                }
            )
            for opt_key in ("poster", "backdrop", "overview", "vote"):
                val = candidate.get(opt_key)
                if val not in (None, ""):
                    record[opt_key] = val
            user_map[key] = record
            if len(user_map) > self.USER_SUBSCRIPTIONS_MAX_PER_USER:
                ordered = sorted(
                    user_map.items(),
                    key=lambda item: int(item[1].get("created_at") or 0),
                    reverse=True,
                )
                user_map = dict(ordered[: self.USER_SUBSCRIPTIONS_MAX_PER_USER])
            store[uid] = user_map
            self._save_user_subscriptions_store(store)
            return newly_recorded

    def _remove_user_subscription(
        self,
        openid: str,
        *,
        mtype: Any,
        media_source: Any,
        media_id: Any,
        season: Optional[int],
        title: str = "",
    ) -> bool:
        """从当前用户的个人订阅关系表中移除匹配条目（不删除 MoviePilot 全站订阅）。"""
        uid = str(openid or "").strip()
        if not uid:
            return False
        mtype_obj = self._media_type(mtype)
        source_obj = self._media_source(media_source)
        mid = str(media_id or "").strip()
        clean_title = str(title or "").strip()
        if not mid and not clean_title:
            return False
        effective_season = season if mtype_obj == MediaType.TV else None
        if mtype_obj == MediaType.TV and not effective_season:
            effective_season = 1
        direct_key = self._user_subscription_key(
            mtype_obj, source_obj, mid, effective_season
        )
        with self._lock:
            store = self._load_user_subscriptions_store()
            user_map = dict(store.get(uid) or {})
            if not user_map:
                return False
            remove_keys: Set[str] = set()
            if direct_key in user_map:
                remove_keys.add(direct_key)
            for k, entry in list(user_map.items()):
                if not isinstance(entry, dict):
                    continue
                if (
                    self._match_user_subscription(
                        {k: entry},
                        mtype=mtype_obj or mtype,
                        media_source=source_obj or media_source,
                        media_id=mid,
                        season=effective_season,
                        title=clean_title,
                    )
                    is not None
                ):
                    remove_keys.add(k)
            if not remove_keys:
                return False
            for k in remove_keys:
                user_map.pop(k, None)
            if user_map:
                store[uid] = user_map
            else:
                store.pop(uid, None)
            self._save_user_subscriptions_store(store)
            return True

    def _mp_subscription_exists(
        self,
        *,
        mtype: Any,
        media_id: str,
        season: Optional[int],
        title: str = "",
    ) -> Optional[bool]:
        """检查 MoviePilot 全站订阅列表中是否仍存在该条目的活跃订阅。"""
        mtype_norm = self._normalize_sub_mtype(mtype)
        mid = str(media_id or "").strip()
        title_norm = str(title or "").strip().lower()
        target_season: Optional[int] = None
        if mtype_norm == "tv":
            target_season = season if isinstance(season, int) and season > 0 else 1
        try:
            all_raw = self._fetch_mp_subscriptions_all(max_items=500)
        except Exception as err:
            logger.debug(f"检查全站订阅状态跳过：{err}")
            return None
        for raw_item in all_raw:
            payload = self._portal_subscription_payload(raw_item)
            sub_mtype = self._normalize_sub_mtype(payload.get("type"))
            if mtype_norm and sub_mtype and sub_mtype != mtype_norm:
                continue
            if mtype_norm == "tv" and target_season is not None:
                try:
                    sub_season = (
                        int(payload.get("season"))
                        if payload.get("season") not in (None, "")
                        else 1
                    )
                except (TypeError, ValueError):
                    sub_season = 1
                if sub_season != target_season:
                    continue
            sub_mid = str(payload.get("media_id") or "").strip()
            if mid and sub_mid and sub_mid == mid:
                return True
            sub_name = str(payload.get("name") or "").strip().lower()
            if not mid and title_norm and sub_name == title_norm:
                return True
        return False

    def _add_subscription(
        self,
        candidate: Dict[str, Any],
        season: Optional[int],
        openid: str = "",
        username: str = "",
    ) -> str:
        """调用宿主订阅链添加单个候选，并同步记入用户的个人订阅关系表。"""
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

        clean_username = str(username or "").strip()
        if not clean_username or clean_username == "已授权用户":
            clean_username = (
                self._subscription_username_for_openid(openid)
                if openid
                else self.USERNAME
            )

        add_args: Dict[str, Any] = {
            "title": title,
            "year": year,
            "mtype": mtype,
            "media_source": source,
            "media_id": media_id,
            "exist_ok": True,
            "username": clean_username,
        }
        if effective_season is not None:
            add_args["season"] = effective_season

        try:
            sid, msg = SubscribeChain().add(**add_args)
        except Exception as err:
            logger.error(f"公众号添加订阅异常：{title} {err}")
            return f"添加订阅失败：{title}（{err}）"
        label = self._format_result_label(candidate, effective_season)
        already_exists_in_mp = bool(msg and "存在" in str(msg))
        if not sid and not already_exists_in_mp:
            reason = str(msg or "未知原因")
            return f"添加订阅失败：{label}（{reason}）"
        newly_mine = False
        if openid:
            newly_mine = self._record_user_subscription(
                openid, candidate, effective_season, sub_id=sid
            )
        if already_exists_in_mp:
            if openid and newly_mine:
                return f"已加入我的订阅（全站追更中）：{label}"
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
        """将枚举或字符串（含常见小写别名）规范化为 MediaSource。"""
        if isinstance(value, MediaSource):
            return value
        if value is None:
            return None
        raw = str(value).strip()
        if not raw:
            return None
        aliases = {
            "tmdb": MediaSource.TMDB,
            "themoviedb": MediaSource.TMDB,
            "douban": MediaSource.Douban,
            "bangumi": MediaSource.Bangumi,
        }
        if raw.lower() in aliases:
            return aliases[raw.lower()]
        try:
            return MediaSource(raw)
        except (TypeError, ValueError):
            return None

    def _is_allowed(self, openid: str) -> bool:
        """白名单内或已关联有效 Emby 账号的 OpenID 允许订阅。"""
        if not openid:
            return False
        if openid in self._openids:
            return True
        identity = self._get_emby_identity(openid)
        if identity is not None and str(identity.get("source") or "").strip() == "admin_bind":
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
                    if str(existing.get("source") or "").strip() in ("manual", "emby_register", "admin_bind"):
                        if code and code in invite_codes:
                            invite_codes.pop(code, None)
                            codes_changed = True
                        continue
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
            if str(entry.get("source") or "").strip() in ("manual", "emby_register", "admin_bind"):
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

    @staticmethod
    def _unwrap_portal_image_source(text: str) -> str:
        """解包宿主内部图片代理路径（如 /api/v1/system/img/0?imgurl=...）并补齐协议。"""
        current = text.strip()
        if not current:
            return ""
        if current.startswith("//"):
            current = f"https:{current}"
        parsed = urlparse(current)
        if "/system/img" in (parsed.path or "") and parsed.query:
            query_map = parse_qs(parsed.query)
            nested = (
                query_map.get("imgurl")
                or query_map.get("url")
                or []
            )
            if nested and str(nested[0]).strip():
                inner = str(nested[0]).strip()
                if inner.startswith("//"):
                    inner = f"https:{inner}"
                if inner.startswith(("http://", "https://")):
                    return inner
        return current

    def _portal_image_url(self, url: Any) -> Optional[str]:
        """将远程图片地址转换为带签名的门户图片代理地址。"""
        if url is None:
            return None
        text = str(url).strip()
        if not text:
            return None
        if text.startswith(f"{self.PORTAL_API_PREFIX}/portal/image"):
            return text
        text = self._unwrap_portal_image_source(text)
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
        now = time.time()
        if not hasattr(self, "_portal_image_cache") or self._portal_image_cache is None:
            self._portal_image_cache = OrderedDict()
            self._portal_image_cache_bytes = 0
        with self._lock:
            cached_img = self._portal_image_cache.get(target)
            if cached_img is not None:
                cached_at, cached_bytes, cached_type = cached_img
                if now - cached_at <= self.PORTAL_IMAGE_CACHE_TTL:
                    self._portal_image_cache.move_to_end(target)
                    return Response(
                        content=cached_bytes,
                        media_type=cached_type,
                        headers={"Cache-Control": "public, max-age=604800, immutable"},
                    )
                self._portal_image_cache.pop(target, None)
                self._portal_image_cache_bytes = max(
                    0, self._portal_image_cache_bytes - len(cached_bytes)
                )
        emby_apikey = self._portal_match_emby_apikey(target)
        fetch_target = self._portal_append_image_api_key(target)
        content = b""
        content_type = "image/jpeg"
        last_status = 0
        candidates = self._portal_image_fetch_candidates(fetch_target)
        if emby_apikey:
            emby_headers = {
                **candidates[0][1],
                "X-Emby-Token": emby_apikey,
            }
            candidates = [
                (fetch_target, emby_headers, {"http": "", "https": ""}),
                (fetch_target, emby_headers, None),
            ]
        for candidate_url, req_headers, req_proxies in candidates:
            req_kwargs: Dict[str, Any] = {
                "headers": req_headers,
                "ua": req_headers.get("User-Agent"),
                "timeout": 12,
            }
            if req_proxies is not None:
                req_kwargs["proxies"] = req_proxies
            try:
                res = RequestUtils(**req_kwargs).get_res(candidate_url)
            except Exception as err:
                logger.debug(f"门户图片代理请求失败：{parsed.netloc} {err}")
                continue
            status_code = int(getattr(res, "status_code", 0) or 0) if res is not None else 0
            last_status = status_code
            if res is None or status_code != 200:
                continue
            body = getattr(res, "content", b"")
            if isinstance(body, str):
                body = body.encode("utf-8")
            if not body:
                continue
            resp_headers = getattr(res, "headers", None) or {}
            raw_type = ""
            if hasattr(resp_headers, "get"):
                raw_type = (
                    resp_headers.get("Content-Type")
                    or resp_headers.get("content-type")
                    or ""
                )
            parsed_type = str(raw_type).split(";")[0].strip().lower()
            if parsed_type.startswith("text/") or parsed_type in {
                "application/json",
                "application/xml",
            }:
                continue
            content = body
            content_type = parsed_type if parsed_type.startswith("image/") else "image/jpeg"
            break
        if not content:
            logger.warning(
                f"门户图片代理上游拉取失败：host={parsed.netloc} last_status={last_status}"
            )
            return Response(status_code=404)
        if len(content) <= 2 * 1024 * 1024:
            with self._lock:
                old = self._portal_image_cache.pop(target, None)
                if old is not None:
                    self._portal_image_cache_bytes = max(
                        0, self._portal_image_cache_bytes - len(old[1])
                    )
                self._portal_image_cache[target] = (time.time(), content, content_type)
                self._portal_image_cache_bytes += len(content)
                while (
                    len(self._portal_image_cache) > self.PORTAL_IMAGE_CACHE_MAX_ITEMS
                    or self._portal_image_cache_bytes > self.PORTAL_IMAGE_CACHE_MAX_BYTES
                ):
                    _, evicted = self._portal_image_cache.popitem(last=False)
                    self._portal_image_cache_bytes = max(
                        0, self._portal_image_cache_bytes - len(evicted[1])
                    )
        return Response(
            content=content,
            media_type=content_type,
            headers={"Cache-Control": "public, max-age=604800, immutable"},
        )

    @classmethod
    def _portal_system_proxy(cls) -> Optional[Dict[str, str]]:
        """读取宿主 MoviePilot 配置的代理字典（用于海外图床回退）。"""
        try:
            from app.sdk.config import settings
        except Exception:
            return None
        proxy = cls._normalize_proxy(getattr(settings, "PROXY", None))
        if not proxy:
            return None
        return {"http": proxy, "https": proxy}

    @classmethod
    def _portal_image_fetch_candidates(
        cls, target: str
    ) -> List[Tuple[str, Dict[str, str], Optional[Dict[str, str]]]]:
        """按图片域名生成带防盗链 Referer、浏览器 UA 与代理策略的请求候选列表。"""
        parsed = urlparse(target)
        host = (parsed.hostname or "").lower()
        base_headers: Dict[str, str] = {
            "User-Agent": (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) "
                "AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 "
                "Mobile/15E148 Safari/604.1"
            ),
            "Accept": "image/jpeg,image/png,image/webp,*/*;q=0.8",
        }
        # 显式空代理绕过容器环境变量 HTTPS_PROXY，避免豆瓣拦截海外代理节点返回 403/418
        direct_proxies: Dict[str, str] = {"http": "", "https": ""}
        sys_proxies = cls._portal_system_proxy()
        if (
            host == "doubanio.com"
            or host.endswith(".doubanio.com")
            or host == "douban.com"
            or host.endswith(".douban.com")
        ):
            movie_ref = {**base_headers, "Referer": "https://movie.douban.com/"}
            mobile_ref = {**base_headers, "Referer": "https://m.douban.com/"}
            candidates: List[Tuple[str, Dict[str, str], Optional[Dict[str, str]]]] = [
                (target, movie_ref, direct_proxies),
                (target, mobile_ref, direct_proxies),
            ]
            # 豆瓣部分镜像节点对 .webp 或特定子域返回 403/418，依次尝试 .jpg 与备用镜像节点
            alt_urls: List[str] = []
            if target.lower().endswith(".webp"):
                alt_urls.append(target[:-5] + ".jpg")
            if host.startswith("img") and host.endswith(".doubanio.com"):
                added_mirrors = 0
                for mirror in (
                    "img2.doubanio.com",
                    "img9.doubanio.com",
                    "img1.doubanio.com",
                    "img3.doubanio.com",
                ):
                    if mirror != host:
                        mirrored = parsed._replace(netloc=mirror).geturl()
                        alt_urls.append(mirrored)
                        if mirrored.lower().endswith(".webp"):
                            alt_urls.append(mirrored[:-5] + ".jpg")
                        added_mirrors += 1
                        if added_mirrors >= 2:
                            break
            for alt_url in alt_urls:
                candidates.append((alt_url, movie_ref, direct_proxies))
            # 海外宿主机直连受限时再尝试系统代理兜底
            if sys_proxies:
                candidates.append((target, movie_ref, sys_proxies))
            return candidates
        if host.endswith(".hdslb.com") or host == "hdslb.com":
            return [
                (
                    target,
                    {**base_headers, "Referer": "https://www.bilibili.com/"},
                    direct_proxies,
                )
            ]
        if host.endswith(".bgm.tv") or host == "bgm.tv" or host.endswith(".bangumi.tv"):
            return [
                (
                    target,
                    {**base_headers, "Referer": "https://bgm.tv/"},
                    sys_proxies,
                )
            ]
        if host == "image.tmdb.org" or host.endswith(".tmdb.org"):
            tmdb_candidates: List[
                Tuple[str, Dict[str, str], Optional[Dict[str, str]]]
            ] = []
            if sys_proxies:
                tmdb_candidates.append((target, base_headers, sys_proxies))
            tmdb_candidates.append((target, base_headers, None))
            return tmdb_candidates
        return [(target, base_headers, None)]

    def _portal_media_server_configs_raw(self) -> Dict[str, Any]:
        """带短 TTL 缓存读取媒体服务器配置，避免海量海报代理重复查询宿主配置。"""
        now = time.time()
        with self._lock:
            cached = getattr(self, "_portal_emby_config_cache", None)
            if cached and now - cached[0] <= self.PORTAL_EMBY_CONFIG_CACHE_TTL:
                return cached[1]
        try:
            configs = MediaServerHelper().get_configs() or {}
        except Exception as err:
            logger.warning(f"读取媒体服务器配置失败：{err}")
            return {}
        if not isinstance(configs, dict):
            return {}
        if configs:
            with self._lock:
                self._portal_emby_config_cache = (time.time(), configs)
        return configs

    def _portal_match_emby_apikey(self, target: str) -> str:
        """匹配目标图片 URL 所属的 Emby/Jellyfin 服务器并返回其 API Key。"""
        parsed = urlparse(target)
        configs = self._portal_media_server_configs_raw()
        if not isinstance(configs, dict):
            return ""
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
                if base_origin == target_origin:
                    return apikey
        return ""

    def _portal_append_image_api_key(self, target: str) -> str:
        """为匹配 Emby/Jellyfin 配置的图片地址补充 API Key，不向外暴露密钥。"""
        parsed = urlparse(target)
        if "api_key=" in parsed.query:
            return target
        apikey = self._portal_match_emby_apikey(target)
        if not apikey:
            return target
        separator = "&" if parsed.query else "?"
        return f"{target}{separator}api_key={quote(apikey, safe='')}"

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
        if identity is not None and (
            self._emby_auto_authorize
            or openid in self._openids
            or str(identity.get("source") or "").strip() in ("emby_register", "admin_bind")
        ):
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
            "whitelist": bool(identity.get("whitelist")),
            "source": str(identity.get("source") or "").strip(),
            "emby_user_id": str(identity.get("emby_user_id") or "").strip(),
            "avatar_tag": str(identity.get("avatar_tag") or "").strip(),
            "avatar_url": str(identity.get("avatar_url") or "").strip(),
        }, None

    def _portal_emby_auth_targets(self) -> List[Dict[str, str]]:
        """读取可用于 Emby/Jellyfin 账号认证的已启用媒体服务器列表（优先 Emby）。"""
        configs = self._portal_media_server_configs_raw()
        emby_targets: List[Dict[str, str]] = []
        jellyfin_targets: List[Dict[str, str]] = []
        if not isinstance(configs, dict):
            return []
        for key, conf in configs.items():
            name = str(getattr(conf, "name", None) or key or "").strip()
            if not name or not bool(getattr(conf, "enabled", False)):
                continue
            stype = str(getattr(conf, "type", "") or "").strip().lower()
            if stype not in {"emby", "jellyfin"}:
                continue
            cfg = getattr(conf, "config", None)
            if not isinstance(cfg, dict):
                continue
            host = str(cfg.get("host") or "").strip().rstrip("/")
            if not host:
                continue
            if not host.startswith(("http://", "https://")):
                host = f"http://{host}"
            apikey = str(cfg.get("apikey") or cfg.get("api_key") or "").strip()
            item = {"name": name, "type": stype, "host": host, "apikey": apikey}
            if stype == "emby":
                emby_targets.append(item)
            else:
                jellyfin_targets.append(item)
        return emby_targets + jellyfin_targets

    @staticmethod
    def _portal_build_emby_avatar_url(
        host: str, prefix: str, emby_user_id: str, avatar_tag: str = ""
    ) -> str:
        """拼接 Emby/Jellyfin 用户头像原始地址。"""
        base = f"{host}{prefix}/Users/{quote(emby_user_id, safe='')}/Images/Primary"
        if avatar_tag:
            return f"{base}?tag={quote(avatar_tag, safe='')}&maxHeight=200&quality=90"
        return f"{base}?maxHeight=200&quality=90"

    @staticmethod
    def _portal_probe_emby_avatar(
        host: str, prefix: str, emby_user_id: str, token: str = ""
    ) -> bool:
        """当 Emby 用户对象未返回 PrimaryImageTag 时，轻量探测头像端点是否存在有效图片。"""
        if not host or not emby_user_id:
            return False
        url = (
            f"{host}{prefix}/Users/{quote(emby_user_id, safe='')}/Images/Primary"
            "?maxHeight=200&quality=90"
        )
        headers: Dict[str, str] = {
            "Accept": "image/jpeg,image/png,image/webp,*/*;q=0.8",
        }
        if token:
            headers["X-Emby-Token"] = token
            url = f"{url}&api_key={quote(token, safe='')}"
        for proxies in ({"http": "", "https": ""}, None):
            req_kwargs: Dict[str, Any] = {"headers": headers, "timeout": 5}
            if proxies is not None:
                req_kwargs["proxies"] = proxies
            try:
                res = RequestUtils(**req_kwargs).get_res(url)
            except Exception:
                continue
            if res is None:
                continue
            status = int(getattr(res, "status_code", 0) or 0)
            if status != 200:
                return False
            body = getattr(res, "content", b"")
            if isinstance(body, str):
                body = body.encode("utf-8")
            if not body:
                return False
            resp_headers = getattr(res, "headers", None) or {}
            ctype = ""
            if hasattr(resp_headers, "get"):
                ctype = str(
                    resp_headers.get("Content-Type")
                    or resp_headers.get("content-type")
                    or ""
                ).split(";")[0].strip().lower()
            if ctype.startswith("text/") or ctype in {"application/json", "application/xml"}:
                return False
            return True
        return False

    def _portal_fetch_emby_user_info(
        self,
        target: Dict[str, str],
        username: str,
        emby_user_id: str = "",
        temp_token: str = "",
    ) -> Optional[Dict[str, str]]:
        """向 Emby/Jellyfin 查询用户 ID 与最新头像信息（不持久化临时令牌）。"""
        host = target["host"]
        stype = target["type"]
        token = str(target.get("apikey") or temp_token or "").strip()
        if not host or not token:
            return None
        prefixes = (
            ["/emby", ""]
            if stype == "emby" and not host.lower().endswith("/emby")
            else [""]
        )
        headers = {
            "Accept": "application/json",
            "X-Emby-Token": token,
        }

        def _get_json(url: str) -> Tuple[int, Any]:
            sep = "&" if "?" in url else "?"
            full_url = f"{url}{sep}api_key={quote(token, safe='')}"
            for proxies in ({"http": "", "https": ""}, None):
                req_kwargs: Dict[str, Any] = {"headers": headers, "timeout": 8}
                if proxies is not None:
                    req_kwargs["proxies"] = proxies
                try:
                    res = RequestUtils(**req_kwargs).get_res(full_url)
                except Exception:
                    continue
                if res is None:
                    continue
                status = int(getattr(res, "status_code", 0) or 0)
                if status != 200:
                    return status, None
                try:
                    return 200, res.json()
                except Exception:
                    return 200, None
            return 0, None

        matched_user: Optional[Dict[str, Any]] = None
        used_prefix = prefixes[0]

        if emby_user_id:
            for prefix in prefixes:
                status, data = _get_json(
                    f"{host}{prefix}/Users/{quote(emby_user_id, safe='')}"
                )
                if status == 404:
                    continue
                if status == 200 and isinstance(data, dict) and data.get("Id"):
                    matched_user = data
                    used_prefix = prefix
                    break
                if status != 0:
                    break

        if matched_user is None and username:
            target_lower = username.lower()
            for prefix in prefixes:
                status, data = _get_json(f"{host}{prefix}/Users")
                if status == 404:
                    continue
                if status == 200 and isinstance(data, list):
                    used_prefix = prefix
                    for item in data:
                        if not isinstance(item, dict):
                            continue
                        if str(item.get("Name") or "").strip() == username:
                            matched_user = item
                            break
                    if matched_user is None:
                        for item in data:
                            if not isinstance(item, dict):
                                continue
                            if str(item.get("Name") or "").strip().lower() == target_lower:
                                matched_user = item
                                break
                    break
                if status != 0:
                    break

        if not isinstance(matched_user, dict):
            return None

        uid = str(matched_user.get("Id") or emby_user_id or "").strip()
        tag = str(matched_user.get("PrimaryImageTag") or "").strip()
        avatar_url = ""
        if uid and tag:
            avatar_url = self._portal_build_emby_avatar_url(host, used_prefix, uid, tag)
        elif uid and self._portal_probe_emby_avatar(host, used_prefix, uid, token):
            avatar_url = self._portal_build_emby_avatar_url(host, used_prefix, uid, "")
        return {
            "emby_user_id": uid,
            "avatar_tag": tag,
            "avatar_url": avatar_url,
            "server": target["name"],
        }

    def _portal_sync_emby_avatar(
        self, identity: Dict[str, Any], force: bool = False
    ) -> Dict[str, Any]:
        """为已绑定 Emby 的用户补全或刷新真实头像，并回写到关联记录中。"""
        if not isinstance(identity, dict):
            return identity
        username = str(identity.get("username") or "").strip()
        is_whitelist_only = bool(identity.get("whitelist"))
        if not username or username == "已授权用户" or is_whitelist_only:
            return identity
        server_name = str(identity.get("server") or "").strip()
        emby_user_id = str(identity.get("emby_user_id") or "").strip()
        cache_key = f"{server_name.lower()}|{username.lower()}|{emby_user_id}"
        now = time.time()
        if not hasattr(self, "_portal_emby_avatar_cache") or self._portal_emby_avatar_cache is None:
            self._portal_emby_avatar_cache = {}
        if not force:
            with self._lock:
                cached = self._portal_emby_avatar_cache.get(cache_key)
                if cached and now - cached[0] <= self.PORTAL_EMBY_AVATAR_CACHE_TTL:
                    info = cached[1]
                    if info:
                        return {**identity, **info}
                    return identity

        targets = self._portal_emby_auth_targets()
        if not targets:
            return identity
        ordered: List[Dict[str, str]] = []
        if server_name:
            for item in targets:
                if item["name"] == server_name or item["name"].lower() == server_name.lower():
                    ordered.append(item)
            for item in targets:
                if item not in ordered:
                    ordered.append(item)
        else:
            ordered = targets

        fetched: Optional[Dict[str, str]] = None
        for target in ordered:
            fetched = self._portal_fetch_emby_user_info(
                target,
                username=username,
                emby_user_id=emby_user_id,
            )
            if fetched is not None:
                break

        with self._lock:
            self._portal_emby_avatar_cache[cache_key] = (
                time.time(),
                {
                    "emby_user_id": fetched["emby_user_id"],
                    "avatar_tag": fetched["avatar_tag"],
                    "avatar_url": fetched["avatar_url"],
                }
                if fetched is not None
                else {},
            )

        if fetched is None:
            return identity

        merged = dict(identity)
        merged["emby_user_id"] = fetched["emby_user_id"]
        merged["avatar_tag"] = fetched["avatar_tag"]
        merged["avatar_url"] = fetched["avatar_url"]
        if not server_name and fetched.get("server"):
            merged["server"] = fetched["server"]

        openid = str(identity.get("openid") or "").strip()
        if openid:
            with self._lock:
                try:
                    stored = self.get_data("emby_identities")
                except Exception:
                    stored = None
                if isinstance(stored, dict) and isinstance(stored.get(openid), dict):
                    current = stored[openid]
                    if str(current.get("username") or "").strip().lower() == username.lower():
                        updated_entry = dict(current)
                        updated_entry["emby_user_id"] = fetched["emby_user_id"]
                        updated_entry["avatar_tag"] = fetched["avatar_tag"]
                        updated_entry["avatar_url"] = fetched["avatar_url"]
                        if updated_entry != current:
                            identities = dict(stored)
                            identities[openid] = updated_entry
                            self.save_data("emby_identities", identities)
        return merged

    def _portal_emby_avatar_url(self, identity: Dict[str, Any]) -> Optional[str]:
        """根据 Emby 用户 ID 与 PrimaryImageTag 构造经门户签名的头像代理地址。"""
        emby_user_id = str(identity.get("emby_user_id") or "").strip()
        avatar_tag = str(identity.get("avatar_tag") or "").strip()
        server_name = str(identity.get("server") or "").strip()
        stored_url = str(identity.get("avatar_url") or "").strip()
        raw_url = ""
        if emby_user_id and avatar_tag:
            targets = self._portal_emby_auth_targets()
            matched = None
            if server_name:
                for target in targets:
                    if target["name"] == server_name:
                        matched = target
                        break
                if matched is None:
                    for target in targets:
                        if target["name"].lower() == server_name.lower():
                            matched = target
                            break
            if matched is None and targets:
                matched = targets[0]
            if matched is not None:
                host = matched["host"]
                if stored_url.startswith(host) and f"tag={quote(avatar_tag, safe='')}" in stored_url:
                    raw_url = stored_url
                else:
                    prefix = (
                        "/emby"
                        if matched["type"] == "emby" and not host.lower().endswith("/emby")
                        else ""
                    )
                    raw_url = self._portal_build_emby_avatar_url(
                        host, prefix, emby_user_id, avatar_tag
                    )
        if not raw_url:
            raw_url = stored_url
        if not raw_url:
            return None
        return self._portal_image_url(raw_url)

    def _authenticate_emby_account(
        self, username: str, password: str, server_name: str = ""
    ) -> Tuple[Optional[Dict[str, Any]], Optional[str], int]:
        """调用 Emby/Jellyfin AuthenticateByName 实时核验账号密码，不保存密码或 Token。"""
        targets = self._portal_emby_auth_targets()
        if not targets:
            return None, "未在 MoviePilot 中配置可用的 Emby 服务器", 503

        selected: List[Dict[str, str]]
        if server_name:
            matched = [t for t in targets if t["name"] == server_name]
            if not matched:
                matched = [t for t in targets if t["name"].lower() == server_name.lower()]
            if not matched:
                return None, f"未找到指定的 Emby 服务器：{server_name}", 400
            selected = matched
        else:
            selected = targets

        auth_failed = False
        last_error = "无法连接到 Emby 服务器，请稍后重试"
        auth_header = (
            'MediaBrowser Client="MoviePilot Portal", '
            'Device="WeChat MiniProgram", '
            'DeviceId="mp-portal-bind", '
            'Version="1.0"'
        )
        for target in selected:
            host = target["host"]
            stype = target["type"]
            urls = (
                [f"{host}/emby/Users/AuthenticateByName", f"{host}/Users/AuthenticateByName"]
                if stype == "emby" and not host.lower().endswith("/emby")
                else [f"{host}/Users/AuthenticateByName"]
            )
            headers = {
                "Accept": "application/json",
                "Content-Type": "application/json",
                "X-Emby-Authorization": auth_header,
            }
            if target["apikey"]:
                headers["X-Emby-Token"] = target["apikey"]
            for idx, url in enumerate(urls):
                try:
                    response = RequestUtils(headers=headers, timeout=10).post_res(
                        url,
                        json={"Username": username, "Pw": password},
                        allow_redirects=False,
                    )
                except Exception as err:
                    logger.warning(f"验证 Emby 账号连接异常（{target['name']}）：{err}")
                    last_error = f"无法连接到服务器 {target['name']}，请稍后重试"
                    break
                if response is None:
                    last_error = f"无法连接到服务器 {target['name']}，请稍后重试"
                    break
                status = int(getattr(response, "status_code", 0) or 0)
                if status == 404 and idx + 1 < len(urls):
                    continue
                if status in (400, 401, 403):
                    auth_failed = True
                    break
                if status != 200:
                    last_error = f"Emby 服务器返回异常（HTTP {status}）"
                    break
                try:
                    data = response.json()
                except Exception:
                    last_error = "Emby 服务器返回格式异常"
                    break
                user_obj = data.get("User") if isinstance(data, dict) else None
                if not isinstance(user_obj, dict):
                    last_error = "Emby 认证响应缺少用户信息"
                    break
                real_username = str(user_obj.get("Name") or username).strip()
                emby_user_id = str(user_obj.get("Id") or "").strip()
                avatar_tag = str(user_obj.get("PrimaryImageTag") or "").strip()
                prefix = "/emby" if "/emby/Users/" in url else ""
                avatar_url = (
                    self._portal_build_emby_avatar_url(host, prefix, emby_user_id, avatar_tag)
                    if emby_user_id and avatar_tag
                    else ""
                )
                if emby_user_id and not avatar_url:
                    temp_token = str(data.get("AccessToken") or "").strip()
                    extra = self._portal_fetch_emby_user_info(
                        target,
                        username=real_username,
                        emby_user_id=emby_user_id,
                        temp_token=temp_token,
                    )
                    if extra:
                        avatar_tag = extra.get("avatar_tag") or avatar_tag
                        avatar_url = extra.get("avatar_url") or avatar_url
                policy = user_obj.get("Policy") if isinstance(user_obj.get("Policy"), dict) else {}
                is_admin = bool(policy.get("IsAdministrator")) and not bool(policy.get("IsDisabled"))
                return {
                    "username": real_username,
                    "server": target["name"],
                    "emby_user_id": emby_user_id,
                    "avatar_tag": avatar_tag,
                    "avatar_url": avatar_url,
                    "is_admin": is_admin,
                }, None, 200
        if auth_failed:
            return None, "Emby 用户名或密码错误，请检查后重试", 422
        return None, last_error, 502

    def _select_emby_register_target(self) -> Tuple[Optional[Dict[str, str]], Optional[str]]:
        """选择用于直连注册的 Emby/Jellyfin 服务器（要求已配置管理员 API Key）。"""
        targets = [t for t in self._portal_emby_auth_targets() if t.get("apikey")]
        if not targets:
            return None, "未在 MoviePilot 中配置带 API Key 的 Emby 服务器"
        desired = str(getattr(self, "_emby_register_server", "") or "").strip()
        if desired:
            for item in targets:
                if item["name"] == desired or item["name"].lower() == desired.lower():
                    return item, None
            return None, f"未找到配置的直连注册服务器：{desired}"
        for item in targets:
            if item["type"] == "emby":
                return item, None
        return targets[0], None

    @classmethod
    def _validate_direct_emby_credentials(
        cls, raw_username: Any, raw_password: Any
    ) -> Tuple[str, str, Optional[str]]:
        """校验直连注册提交的 Emby 用户名与密码格式。"""
        username = str(raw_username or "").strip()
        password = "" if raw_password is None else str(raw_password)
        if not (cls.DIRECT_EMBY_USER_MIN_LEN <= len(username) <= cls.DIRECT_EMBY_USER_MAX_LEN):
            return (
                "",
                "",
                f"用户名长度需为 {cls.DIRECT_EMBY_USER_MIN_LEN}-{cls.DIRECT_EMBY_USER_MAX_LEN} 位",
            )
        if any(
            ch.isspace() or ord(ch) < 32 or ord(ch) == 127 or ch in '/\\:?*"<>|'
            for ch in username
        ):
            return "", "", "用户名不能包含空格或特殊符号"
        if not (cls.DIRECT_EMBY_PASS_MIN_LEN <= len(password) <= cls.DIRECT_EMBY_PASS_MAX_LEN):
            return (
                "",
                "",
                f"密码长度需为 {cls.DIRECT_EMBY_PASS_MIN_LEN}-{cls.DIRECT_EMBY_PASS_MAX_LEN} 位",
            )
        if "\x00" in password:
            return "", "", "密码包含无效字符"
        return username, password, None

    @staticmethod
    def _safe_emby_register_policy(
        base_policy: Optional[Dict[str, Any]], *, from_template: bool
    ) -> Dict[str, Any]:
        """构造新用户的最小安全 Emby Policy，强制关闭管理员与删除内容权限。"""
        policy: Dict[str, Any] = dict(base_policy) if isinstance(base_policy, dict) else {}
        policy["IsAdministrator"] = False
        policy["IsHidden"] = False
        policy["IsDisabled"] = False
        policy["EnableContentDeletion"] = False
        policy["EnableContentDeletionFromFolders"] = []
        policy["EnableRemoteControlOfOtherUsers"] = False
        policy["EnableSharedDeviceControl"] = False
        policy["EnableLiveTvManagement"] = False
        policy.setdefault("EnableRemoteAccess", True)
        policy.setdefault("EnableMediaPlayback", True)
        policy.setdefault("EnableAudioPlaybackTranscoding", True)
        policy.setdefault("EnableVideoPlaybackTranscoding", True)
        policy.setdefault("EnablePlaybackRemuxing", True)
        if not from_template:
            policy["EnableAllFolders"] = True
        return policy

    @staticmethod
    def _delete_emby_user_best_effort(
        base_url: str, user_id: str, headers: Dict[str, str]
    ) -> None:
        """创建失败时尝试回滚删除半成品 Emby 用户，避免残留无密码账号。"""
        if not user_id:
            return
        url = f"{base_url}/Users/{quote(user_id, safe='')}"
        try:
            req = RequestUtils(headers=headers, timeout=10)
            if hasattr(req, "delete_res"):
                req.delete_res(url)
            elif hasattr(req, "request"):
                req.request("DELETE", url)
        except Exception as err:
            logger.warning(f"回滚删除 Emby 用户 {user_id} 失败：{err}")

    def _create_emby_account(
        self, username: str, password: str
    ) -> Tuple[Optional[Dict[str, Any]], Optional[str], int]:
        """直连 Emby 官方 REST API 创建用户、设置密码并下发安全权限策略。"""
        target, err = self._select_emby_register_target()
        if target is None:
            return None, err or "未配置可用的 Emby 服务器", 503

        host = target["host"]
        stype = target["type"]
        prefixes = (
            ["/emby", ""]
            if stype == "emby" and not host.lower().endswith("/emby")
            else [""]
        )
        headers = {
            "Accept": "application/json",
            "Content-Type": "application/json",
            "X-Emby-Token": target["apikey"],
        }

        base_url = ""
        users_list: Optional[List[Dict[str, Any]]] = None
        for idx, prefix in enumerate(prefixes):
            candidate_base = f"{host}{prefix}"
            try:
                res = RequestUtils(headers=headers, timeout=10).get_res(f"{candidate_base}/Users")
            except Exception as exc:
                logger.warning(f"直连 Emby 查询用户列表失败（{target['name']}）：{exc}")
                return None, f"无法连接到 Emby 服务器 {target['name']}，请稍后重试", 502
            if res is None:
                return None, f"无法连接到 Emby 服务器 {target['name']}，请稍后重试", 502
            status = int(getattr(res, "status_code", 0) or 0)
            if status == 404 and idx + 1 < len(prefixes):
                continue
            if status in (401, 403):
                return None, "MoviePilot 中配置的 Emby API Key 无管理员权限，请联系管理员", 503
            if status != 200:
                return None, f"Emby 服务器返回异常（HTTP {status}）", 502
            try:
                parsed = res.json()
            except Exception:
                return None, "Emby 服务器返回格式异常", 502
            if isinstance(parsed, list):
                users_list = [u for u in parsed if isinstance(u, dict)]
                base_url = candidate_base
                break
            return None, "Emby 用户列表格式异常", 502

        if not base_url or users_list is None:
            return None, "无法定位 Emby 用户接口地址", 502

        template_name = str(getattr(self, "_emby_register_template_user", "") or "").strip()
        template_policy: Optional[Dict[str, Any]] = None
        for existing in users_list:
            existing_name = str(existing.get("Name") or "").strip()
            if existing_name.lower() == username.lower():
                return None, "该用户名已被使用，请换一个用户名", 409
            if template_name and existing_name.lower() == template_name.lower():
                if isinstance(existing.get("Policy"), dict):
                    template_policy = dict(existing["Policy"])

        if template_name and template_policy is None:
            return None, f"未找到配置的权限模板用户「{template_name}」，请联系管理员检查插件配置", 503

        # 1) 创建用户
        try:
            create_res = RequestUtils(headers=headers, timeout=10).post_res(
                f"{base_url}/Users/New",
                json={"Name": username},
                allow_redirects=False,
            )
        except Exception as exc:
            logger.warning(f"直连 Emby 创建用户失败（{target['name']}）：{exc}")
            return None, "创建 Emby 用户时连接失败，请稍后重试", 502
        if create_res is None:
            return None, "创建 Emby 用户时无响应，请稍后重试", 502
        create_status = int(getattr(create_res, "status_code", 0) or 0)
        if create_status == 400:
            return None, "该用户名不可用或已存在，请更换用户名重试", 409
        if create_status not in (200, 201):
            return None, f"创建 Emby 用户失败（HTTP {create_status}）", 502
        try:
            created_obj = create_res.json()
        except Exception:
            return None, "Emby 创建用户响应格式异常", 502
        if not isinstance(created_obj, dict) or not str(created_obj.get("Id") or "").strip():
            return None, "Emby 创建用户响应缺少用户 ID", 502

        user_id = str(created_obj.get("Id") or "").strip()
        real_username = str(created_obj.get("Name") or username).strip()

        # 2) 设置密码（失败立即回滚删除该用户）
        try:
            pw_res = RequestUtils(headers=headers, timeout=10).post_res(
                f"{base_url}/Users/{quote(user_id, safe='')}/Password",
                json={"Id": user_id, "NewPw": password, "ResetPassword": False},
                allow_redirects=False,
            )
        except Exception as exc:
            logger.warning(f"直连 Emby 设置密码失败（{real_username}）：{exc}")
            self._delete_emby_user_best_effort(base_url, user_id, headers)
            return None, "设置 Emby 密码失败，已回滚，请重试", 502
        pw_status = int(getattr(pw_res, "status_code", 0) or 0) if pw_res is not None else 0
        if pw_status not in (200, 204):
            self._delete_emby_user_best_effort(base_url, user_id, headers)
            return None, f"设置 Emby 密码失败（HTTP {pw_status or '无响应'}），已回滚", 502

        # 3) 下发最小安全权限策略（失败同样回滚）
        base_policy = template_policy if template_policy is not None else created_obj.get("Policy")
        safe_policy = self._safe_emby_register_policy(
            base_policy if isinstance(base_policy, dict) else None,
            from_template=template_policy is not None,
        )
        try:
            pol_res = RequestUtils(headers=headers, timeout=10).post_res(
                f"{base_url}/Users/{quote(user_id, safe='')}/Policy",
                json=safe_policy,
                allow_redirects=False,
            )
        except Exception as exc:
            logger.warning(f"直连 Emby 设置权限策略失败（{real_username}）：{exc}")
            self._delete_emby_user_best_effort(base_url, user_id, headers)
            return None, "配置 Emby 账号权限失败，已回滚，请重试", 502
        pol_status = int(getattr(pol_res, "status_code", 0) or 0) if pol_res is not None else 0
        if pol_status not in (200, 204):
            self._delete_emby_user_best_effort(base_url, user_id, headers)
            return None, f"配置 Emby 账号权限失败（HTTP {pol_status or '无响应'}），已回滚", 502

        return {
            "username": real_username,
            "server": target["name"],
            "emby_user_id": user_id,
            "avatar_tag": "",
            "avatar_url": "",
        }, None, 200

    def _verify_emby_user_active(self, identity: Dict[str, Any]) -> Optional[bool]:
        """校验直连注册的 Emby 用户是否仍然存在且未被禁用；网络异常返回 None 避免误踢。"""
        if str(identity.get("source") or "").strip() != "emby_register":
            return True
        emby_user_id = str(identity.get("emby_user_id") or "").strip()
        if not emby_user_id:
            return None
        targets = [t for t in self._portal_emby_auth_targets() if t.get("apikey")]
        if not targets:
            return None
        server_name = str(identity.get("server") or "").strip()
        matched = next(
            (t for t in targets if server_name and t["name"].lower() == server_name.lower()),
            targets[0],
        )
        host = matched["host"]
        prefixes = (
            ["/emby", ""]
            if matched["type"] == "emby" and not host.lower().endswith("/emby")
            else [""]
        )
        headers = {"Accept": "application/json", "X-Emby-Token": matched["apikey"]}
        for idx, prefix in enumerate(prefixes):
            url = f"{host}{prefix}/Users/{quote(emby_user_id, safe='')}"
            try:
                res = RequestUtils(headers=headers, timeout=6).get_res(url)
            except Exception:
                return None
            if res is None:
                return None
            status = int(getattr(res, "status_code", 0) or 0)
            if status == 404:
                if idx + 1 < len(prefixes):
                    continue
                return False
            if status == 200:
                try:
                    data = res.json()
                except Exception:
                    return None
                policy = data.get("Policy") if isinstance(data, dict) else None
                if isinstance(policy, dict) and bool(policy.get("IsDisabled")):
                    return False
                return True
            return None
        return None

    def _revoke_emby_identity(self, openid: str, reason: str) -> None:
        """Emby 账号被删除或禁用时，收回对应门户授权与活动会话。"""
        with self._lock:
            stored = self.get_data("emby_identities")
            identities: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
            if identities.pop(openid, None) is not None:
                self.save_data("emby_identities", identities)
                self._emby_linked_openids = {
                    str(key)
                    for key, item in identities.items()
                    if key and isinstance(item, dict) and item.get("username")
                }
            if self._portal_identity(openid) is None:
                sessions = self._portal_load_sessions()
                kept = {
                    k: v
                    for k, v in sessions.items()
                    if not (isinstance(v, dict) and str(v.get("openid") or "").strip() == openid)
                }
                if len(kept) != len(sessions):
                    self._portal_save_sessions(kept)
            logger.info(f"门户账号 {openid} 已收回 Emby 权限：{reason}")

    def _notify_direct_emby_register(
        self, created: Dict[str, Any], invite_code: str, *, channel: str = "微信小程序"
    ) -> None:
        """直连 Emby 注册成功后通知管理员。"""
        if not self._emby_notify:
            return
        title = "Emby 新用户注册通知"
        username = str(created.get("username") or "未知用户").strip()
        server = str(created.get("server") or "").strip()
        lines = [
            f"有新用户通过{channel}完成 Emby 直连注册：",
            f"用户名：{username}",
        ]
        if server:
            lines.append(f"服务器：{server}")
        if invite_code:
            lines.append(f"使用邀请码：{invite_code}")
        text = "\n".join(lines)
        target = self._emby_notify_openid
        if target:
            self._remember_result(target, f"{title}\n{text}")
        try:
            self.post_message(mtype=MessageType.Plugin, title=title, text=text)
        except Exception as err:
            logger.error(f"发送直连 Emby 注册通知到 MoviePilot 失败：{err}")
        if target and self._can_push():
            self._send_custom_message(target, f"{title}\n{text}")

    def _select_emby_admin_target(
        self, preferred_server: str = ""
    ) -> Tuple[Optional[Dict[str, str]], Optional[str]]:
        """选择用于管理中心的 Emby/Jellyfin 服务器（要求配置管理员 API Key）。"""
        targets = [t for t in self._portal_emby_auth_targets() if t.get("apikey")]
        if not targets:
            return None, "未在 MoviePilot 中配置带 API Key 的 Emby 服务器"
        desired = str(preferred_server or "").strip()
        if desired:
            for item in targets:
                if item["name"] == desired or item["name"].lower() == desired.lower():
                    return item, None
            return None, f"未找到指定的 Emby 服务器：{desired}"
        reg_server = str(getattr(self, "_emby_register_server", "") or "").strip()
        if reg_server:
            for item in targets:
                if item["name"] == reg_server or item["name"].lower() == reg_server.lower():
                    return item, None
        for item in targets:
            if item["type"] == "emby":
                return item, None
        return targets[0], None

    @staticmethod
    def _emby_target_prefixes(target: Dict[str, str]) -> List[str]:
        host = str(target.get("host") or "").rstrip("/")
        stype = str(target.get("type") or "").lower()
        return ["/emby", ""] if stype == "emby" and not host.lower().endswith("/emby") else [""]

    def _emby_fetch_users(
        self, target: Dict[str, str]
    ) -> Tuple[Optional[str], Optional[List[Dict[str, Any]]], Optional[str], int]:
        """拉取指定 Emby 服务器的全部用户列表，返回 (base_url, users, err_msg, status)。"""
        host = str(target.get("host") or "").rstrip("/")
        headers = {
            "Accept": "application/json",
            "Content-Type": "application/json",
            "X-Emby-Token": str(target.get("apikey") or ""),
        }
        prefixes = self._emby_target_prefixes(target)
        for idx, prefix in enumerate(prefixes):
            candidate_base = f"{host}{prefix}"
            try:
                res = RequestUtils(headers=headers, timeout=10).get_res(f"{candidate_base}/Users")
            except Exception as exc:
                logger.warning(f"查询 Emby 用户列表失败（{target.get('name')}）：{exc}")
                return None, None, f"无法连接到 Emby 服务器 {target.get('name')}", 502
            if res is None:
                return None, None, f"无法连接到 Emby 服务器 {target.get('name')}", 502
            status = int(getattr(res, "status_code", 0) or 0)
            if status == 404 and idx + 1 < len(prefixes):
                continue
            if status in (401, 403):
                return None, None, "MoviePilot 中配置的 Emby API Key 无管理员权限", 503
            if status != 200:
                return None, None, f"Emby 服务器返回异常（HTTP {status}）", 502
            try:
                parsed = res.json()
            except Exception:
                return None, None, "Emby 服务器返回格式异常", 502
            if isinstance(parsed, list):
                return candidate_base, [u for u in parsed if isinstance(u, dict)], None, 200
            return None, None, "Emby 用户列表格式异常", 502
        return None, None, "无法定位 Emby 用户接口地址", 502

    def _emby_fetch_user_detail(
        self, target: Dict[str, str], user_id: str
    ) -> Tuple[Optional[str], Optional[Dict[str, Any]], Optional[str], int]:
        """按 Emby 用户 ID 查询单个用户详情，返回 (base_url, user_obj, err_msg, status)。"""
        uid = str(user_id or "").strip()
        if not uid:
            return None, None, "缺少 Emby 用户 ID", 400
        host = str(target.get("host") or "").rstrip("/")
        headers = {
            "Accept": "application/json",
            "Content-Type": "application/json",
            "X-Emby-Token": str(target.get("apikey") or ""),
        }
        prefixes = self._emby_target_prefixes(target)
        for idx, prefix in enumerate(prefixes):
            candidate_base = f"{host}{prefix}"
            try:
                res = RequestUtils(headers=headers, timeout=8).get_res(
                    f"{candidate_base}/Users/{quote(uid, safe='')}"
                )
            except Exception as exc:
                logger.warning(f"查询 Emby 用户 {uid} 详情失败（{target.get('name')}）：{exc}")
                return None, None, f"无法连接到 Emby 服务器 {target.get('name')}", 502
            if res is None:
                return None, None, f"无法连接到 Emby 服务器 {target.get('name')}", 502
            status = int(getattr(res, "status_code", 0) or 0)
            if status == 404:
                if idx + 1 < len(prefixes):
                    continue
                return candidate_base, None, "未找到该 Emby 用户", 404
            if status in (401, 403):
                return None, None, "MoviePilot 中配置的 Emby API Key 无管理员权限", 503
            if status != 200:
                return None, None, f"Emby 服务器返回异常（HTTP {status}）", 502
            try:
                parsed = res.json()
            except Exception:
                return None, None, "Emby 服务器返回格式异常", 502
            if isinstance(parsed, dict) and str(parsed.get("Id") or "").strip():
                return candidate_base, parsed, None, 200
            return None, None, "Emby 用户数据格式异常", 502
        return None, None, "未找到该 Emby 用户", 404

    def _emby_check_is_admin(
        self, identity: Dict[str, Any], force_refresh: bool = False
    ) -> bool:
        """核验门户用户是否具备管理员权限（OpenID 白名单或 Emby Policy.IsAdministrator）。"""
        self._ensure_state()
        openid = str(identity.get("openid") or "").strip()
        admin_openids = getattr(self, "_portal_admin_openids", set()) or set()
        if openid and openid in admin_openids:
            return True

        username = str(identity.get("username") or "").strip()
        if not username or username == "已授权用户" or bool(identity.get("whitelist")):
            return False

        server_name = str(identity.get("server") or "").strip()
        emby_user_id = str(identity.get("emby_user_id") or "").strip()
        cache_key = f"{server_name.lower()}:{emby_user_id or username.lower()}"
        now = time.time()
        if not force_refresh:
            with self._lock:
                cached = self._portal_admin_cache.get(cache_key)
                if cached is not None and cached[0] > now:
                    return bool(cached[1])

        target, _err = self._select_emby_admin_target(server_name)
        if target is None:
            return False

        is_admin = False
        resolved_ok = False
        if emby_user_id:
            _base, user_obj, _uerr, ustatus = self._emby_fetch_user_detail(target, emby_user_id)
            if ustatus == 200 and isinstance(user_obj, dict):
                policy = user_obj.get("Policy") if isinstance(user_obj.get("Policy"), dict) else {}
                is_admin = bool(policy.get("IsAdministrator")) and not bool(policy.get("IsDisabled"))
                resolved_ok = True
            elif ustatus == 404:
                is_admin = False
                resolved_ok = True
        if not resolved_ok:
            _base, users_list, _lerr, lstatus = self._emby_fetch_users(target)
            if lstatus == 200 and isinstance(users_list, list):
                matched = next(
                    (
                        u
                        for u in users_list
                        if (emby_user_id and str(u.get("Id") or "").strip() == emby_user_id)
                        or str(u.get("Name") or "").strip().lower() == username.lower()
                    ),
                    None,
                )
                if isinstance(matched, dict):
                    policy = matched.get("Policy") if isinstance(matched.get("Policy"), dict) else {}
                    is_admin = bool(policy.get("IsAdministrator")) and not bool(policy.get("IsDisabled"))
                else:
                    is_admin = False
                resolved_ok = True

        if resolved_ok:
            with self._lock:
                self._portal_admin_cache[cache_key] = (now + 60.0, is_admin)
            return is_admin
        return False

    async def _portal_require_admin(
        self, request: Request
    ) -> Tuple[Optional[Dict[str, Any]], Optional[Response]]:
        """校验管理中心请求：先验门户会话，再实时核验管理员权限（失败即拒绝）。"""
        self._ensure_state()
        if not self._enabled:
            return None, self._portal_error("插件未启用", 503)
        session, error = self._portal_authenticate(request)
        if error is not None or session is None:
            return None, error or self._portal_error("登录已失效，请重新登录", 401)
        is_admin = await asyncio.to_thread(self._emby_check_is_admin, session, True)
        if not is_admin:
            return None, self._portal_error("需要管理员权限才能访问管理中心", 403)
        return {**session, "is_admin": True}, None

    def _portal_revoke_user_sessions(self, openids: Set[str]) -> int:
        """撤销指定 OpenID 集合对应的全部门户活动会话，返回撤销条数。"""
        targets = {str(o).strip() for o in openids if str(o).strip()}
        if not targets:
            return 0
        with self._lock:
            sessions = self._portal_load_sessions()
            kept = {
                k: v
                for k, v in sessions.items()
                if not (isinstance(v, dict) and str(v.get("openid") or "").strip() in targets)
            }
            removed = len(sessions) - len(kept)
            if removed > 0:
                self._portal_save_sessions(kept)
            return removed

    def _find_matching_portal_openids(
        self,
        *,
        emby_user_id: str = "",
        username: str = "",
        server: str = "",
    ) -> List[Tuple[str, Dict[str, Any]]]:
        """按 Emby 用户 ID 或用户名反查关联的门户 emby_identities 记录。"""
        uid = str(emby_user_id or "").strip()
        uname = str(username or "").strip().lower()
        srv = str(server or "").strip().lower()
        stored = self.get_data("emby_identities")
        if not isinstance(stored, dict):
            return []
        matches: List[Tuple[str, Dict[str, Any]]] = []
        for openid, item in stored.items():
            if not openid or not isinstance(item, dict):
                continue
            item_uid = str(item.get("emby_user_id") or "").strip()
            item_name = str(item.get("username") or "").strip().lower()
            item_srv = str(item.get("server") or "").strip().lower()
            if srv and item_srv and item_srv != srv:
                continue
            if (uid and item_uid and item_uid == uid) or (uname and item_name and item_name == uname):
                matches.append((str(openid), item))
        return matches

    @staticmethod
    def _is_same_admin_target(
        admin_session: Dict[str, Any],
        *,
        target_user_id: str = "",
        target_username: str = "",
        target_server: str = "",
        matched_openids: Optional[Set[str]] = None,
    ) -> bool:
        """判断目标用户是否为当前管理员自身，防止管理员误禁用、删号或改密自己。"""
        admin_openid = str(admin_session.get("openid") or "").strip()
        if admin_openid and matched_openids and admin_openid in matched_openids:
            return True
        admin_uid = str(admin_session.get("emby_user_id") or "").strip()
        if admin_uid and target_user_id and admin_uid == str(target_user_id).strip():
            return True
        admin_name = str(admin_session.get("username") or "").strip().lower()
        admin_server = str(admin_session.get("server") or "").strip().lower()
        t_name = str(target_username or "").strip().lower()
        t_server = str(target_server or "").strip().lower()
        if admin_name and t_name and admin_name == t_name:
            if not admin_server or not t_server or admin_server == t_server:
                return True
        return False

    def _portal_user_payload(self, identity: Dict[str, Any]) -> Dict[str, Any]:
        """构造返回给门户前端的用户信息。"""
        username = str(identity.get("username") or "").strip()
        server = str(identity.get("server") or "").strip()
        is_whitelist_only = bool(identity.get("whitelist"))
        emby_bound = bool(username and username != "已授权用户" and not is_whitelist_only)
        openid = str(identity.get("openid") or "").strip()
        source = str(identity.get("source") or ("wizarr" if emby_bound else "")).strip()
        avatar = self._portal_emby_avatar_url(identity) if emby_bound else None
        emby_servers = [t["name"] for t in self._portal_emby_auth_targets()]
        payload: Dict[str, Any] = {
            "username": username,
            "server": server,
        }
        if emby_bound:
            payload["emby_bound"] = True
            if source:
                payload["emby_source"] = source
            if openid and openid in self._openids:
                payload["can_unbind_emby"] = True
        if avatar:
            payload["avatar"] = avatar
        if emby_servers:
            payload["emby_servers"] = emby_servers
        if identity.get("mini_link_id"):
            payload["wechat_linked"] = True
        public_url = str(getattr(self, "_emby_public_url", "") or "").strip()
        if public_url:
            payload["emby_url"] = public_url
        admin_openids = getattr(self, "_portal_admin_openids", set()) or set()
        if bool(identity.get("is_admin")) or (openid and openid in admin_openids):
            payload["is_admin"] = True
        return payload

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
            link_id = links[openid]["id"]
            login_identity = {**identity, "openid": openid}
        if str(login_identity.get("source") or "").strip() == "emby_register":
            active = await asyncio.to_thread(self._verify_emby_user_active, login_identity)
            if active is False:
                self._revoke_emby_identity(openid, "Emby 账号已被删除或禁用")
                return self._portal_error("你的 Emby 账号已被删除或禁用，门户权限已收回", 403)
        if not login_identity.get("avatar_tag") and not login_identity.get("avatar_url"):
            login_identity = await asyncio.to_thread(
                self._portal_sync_emby_avatar, login_identity, False
            )
        login_identity["is_admin"] = await asyncio.to_thread(
            self._emby_check_is_admin, login_identity, False
        )
        with self._lock:
            return self._portal_login_response(openid, login_identity, link_id)

    async def api_portal_emby_register(self, request: Request) -> Response:
        """小程序登录页凭一次性邀请码直连 Emby 注册账号并自动微信登录。"""
        self._ensure_state()
        appid, secret = self._mini_appid, self._mini_appsecret
        if not self._enabled:
            return self._portal_error("插件未启用", 503)
        if not appid or not secret:
            return self._portal_error("未配置小程序 AppID/AppSecret，无法使用小程序直连注册", 503)
        client = self._portal_client_key(request)
        if self._portal_login_blocked(client):
            return self._portal_error("注册尝试过于频繁，请稍后再试", 429)

        body = await self._portal_read_json(request)
        js_code = body.get("js_code")
        if not isinstance(js_code, str) or not 1 <= len(js_code.strip()) <= 256:
            return self._portal_error("请在微信小程序内重新提交注册", 400)
        username, password, cred_err = self._validate_direct_emby_credentials(
            body.get("username"), body.get("password")
        )
        if cred_err:
            return self._portal_error(cred_err, 400)
        raw_invite = body.get("invite_code")
        if not self._normalize_invite_code(raw_invite):
            return self._portal_error("请输入有效的一次性邀请码", 400)

        subject = await asyncio.to_thread(self._exchange_mini_code, appid, secret, js_code)
        if not subject:
            self._portal_record_login_failure(client)
            return self._portal_error("微信身份验证失败，请重试", 502)

        with self._lock:
            if not self._enabled or (appid, secret) != (self._mini_appid, self._mini_appsecret):
                return self._portal_error("登录配置已变更，请重试", 503)
            if self._portal_login_blocked(subject):
                return self._portal_error("注册尝试过于频繁，请稍后再试", 429)
            links = self._mini_links()
            owner = next((key for key, link in links.items() if link.get("subject") == subject), None)
            if owner:
                existing = self._get_emby_identity(owner)
                if existing is not None:
                    return self._portal_error(
                        "当前微信已绑定 Emby 账号，请直接点击「微信一键登录」", 409
                    )
                target_openid = owner
            else:
                target_openid = f"mini:{subject[:32]}"
                existing = self._get_emby_identity(target_openid)
                if existing is not None:
                    return self._portal_error(
                        "当前微信已注册过 Emby 账号，请直接点击「微信一键登录」", 409
                    )

            invite_code, inv_err = self._reserve_register_invite(raw_invite)
            if not invite_code:
                self._portal_record_login_failure(client)
                self._portal_record_login_failure(subject)
                return self._portal_error(inv_err or "邀请码无效或已被使用", 403)

        try:
            created, err_msg, err_status = await asyncio.to_thread(
                self._create_emby_account, username, password
            )
        except Exception as exc:
            self._release_register_invite(invite_code)
            logger.warning(f"直连 Emby 注册异常：{exc}")
            return self._portal_error("注册 Emby 账号时发生异常，请稍后重试", 502)

        if created is None:
            self._release_register_invite(invite_code)
            return self._portal_error(err_msg or "注册 Emby 账号失败", err_status)

        with self._lock:
            self._consume_register_invite(
                invite_code,
                username=created["username"],
                server=created["server"],
                openid=target_openid,
            )
            stored = self.get_data("emby_identities")
            identities: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
            entry: Dict[str, Any] = {
                "openid": target_openid,
                "username": created["username"],
                "server": created["server"],
                "emby_user_id": created["emby_user_id"],
                "avatar_tag": "",
                "avatar_url": "",
                "source": "emby_register",
                "invite_code": invite_code,
                "linked_at": int(time.time()),
            }
            identities[target_openid] = entry
            self.save_data("emby_identities", identities)
            self._emby_linked_openids = {
                str(key)
                for key, item in identities.items()
                if key and isinstance(item, dict) and item.get("username")
            }
            links = self._mini_links()
            link_entry = links.get(target_openid)
            if not isinstance(link_entry, dict) or link_entry.get("subject") != subject:
                link_entry = {
                    "appid": appid,
                    "subject": subject,
                    "id": secrets.token_hex(16),
                }
                links[target_openid] = link_entry
                self.save_data("portal_mini_links", links)
            link_id = str(link_entry.get("id") or "")
            self._portal_clear_login_failures(client)
            self._portal_clear_login_failures(subject)
            token = self._create_portal_session(target_openid, entry, link_id)
            user_payload = self._portal_user_payload({**entry, "mini_link_id": link_id})
            logger.info(
                f"小程序用户 {target_openid} 已凭邀请码 {invite_code} 直连注册 Emby 账号 {entry['username']}（{entry['server']}）"
            )

        await asyncio.to_thread(
            self._notify_direct_emby_register, created, invite_code, channel="微信小程序登录页"
        )
        return self._portal_ok(
            {
                "token": token,
                "user": user_payload,
                "emby_url": str(getattr(self, "_emby_public_url", "") or "").strip(),
            },
            f"Emby 账号 {created['username']} 注册成功",
        )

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
        user = self._portal_user_payload({**identity, "openid": openid, "mini_link_id": link_id})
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
        login_identity = {**identity, "openid": openid}
        if not login_identity.get("avatar_tag") and not login_identity.get("avatar_url"):
            login_identity = await asyncio.to_thread(
                self._portal_sync_emby_avatar, login_identity, False
            )
        login_identity["is_admin"] = await asyncio.to_thread(
            self._emby_check_is_admin, login_identity, False
        )
        with self._lock:
            return self._portal_login_response(openid, login_identity)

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
        """返回当前门户登录用户（自动补全/刷新 Emby 头像，并在刷新时核验直连账号状态）。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        assert session is not None
        force_refresh = str(
            request.query_params.get("refresh") or ""
        ).strip().lower() in {"1", "true", "yes"}
        if force_refresh and str(session.get("source") or "").strip() == "emby_register":
            active = await asyncio.to_thread(self._verify_emby_user_active, session)
            if active is False:
                self._revoke_emby_identity(
                    str(session.get("openid") or "").strip(),
                    "Emby 账号已被删除或禁用",
                )
                return self._portal_error("你的 Emby 账号已被删除或禁用，门户权限已收回", 401)
        session = await asyncio.to_thread(
            self._portal_sync_emby_avatar, session, force_refresh
        )
        is_admin = await asyncio.to_thread(
            self._emby_check_is_admin, session, force_refresh
        )
        return self._portal_ok(self._portal_user_payload({**session, "is_admin": is_admin}))

    async def api_portal_me_emby_register(self, request: Request) -> Response:
        """已登录但未绑定 Emby 的用户在「我的」页凭一次性邀请码直连注册 Emby。"""
        self._ensure_state()
        if not self._enabled:
            return self._portal_error("插件未启用", 503)
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        assert session is not None
        openid = str(session.get("openid") or "").strip()
        rate_key = f"emby_register:{openid}"
        if self._portal_login_blocked(rate_key):
            return self._portal_error("注册尝试过于频繁，请稍后再试", 429)

        body = await self._portal_read_json(request)
        username, password, cred_err = self._validate_direct_emby_credentials(
            body.get("username"), body.get("password")
        )
        if cred_err:
            return self._portal_error(cred_err, 400)
        raw_invite = body.get("invite_code")
        if not self._normalize_invite_code(raw_invite):
            return self._portal_error("请输入有效的一次性邀请码", 400)

        with self._lock:
            existing = self._get_emby_identity(openid)
            if existing is not None:
                return self._portal_error("当前账号已绑定 Emby，如需更换请使用绑定功能", 409)
            invite_code, inv_err = self._reserve_register_invite(raw_invite)
            if not invite_code:
                self._portal_record_login_failure(rate_key)
                return self._portal_error(inv_err or "邀请码无效或已被使用", 403)

        try:
            created, err_msg, err_status = await asyncio.to_thread(
                self._create_emby_account, username, password
            )
        except Exception as exc:
            self._release_register_invite(invite_code)
            logger.warning(f"已登录用户直连 Emby 注册异常：{exc}")
            return self._portal_error("注册 Emby 账号时发生异常，请稍后重试", 502)

        if created is None:
            self._release_register_invite(invite_code)
            return self._portal_error(err_msg or "注册 Emby 账号失败", err_status)

        self._portal_clear_login_failures(rate_key)
        with self._lock:
            fresh_session, fresh_error = self._portal_check_session(request)
            if fresh_error is not None or fresh_session is None:
                self._consume_register_invite(
                    invite_code,
                    username=created["username"],
                    server=created["server"],
                    openid=openid,
                )
                return fresh_error or self._portal_error("登录已失效，请重新登录", 401)
            self._consume_register_invite(
                invite_code,
                username=created["username"],
                server=created["server"],
                openid=openid,
            )
            stored = self.get_data("emby_identities")
            identities: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
            entry: Dict[str, Any] = {
                "openid": openid,
                "username": created["username"],
                "server": created["server"],
                "emby_user_id": created["emby_user_id"],
                "avatar_tag": "",
                "avatar_url": "",
                "source": "emby_register",
                "invite_code": invite_code,
                "linked_at": int(time.time()),
            }
            identities[openid] = entry
            self.save_data("emby_identities", identities)
            self._emby_linked_openids = {
                str(key)
                for key, item in identities.items()
                if key and isinstance(item, dict) and item.get("username")
            }
            sessions = self._portal_load_sessions()
            token_hash = str(fresh_session.get("token_hash") or "")
            if token_hash and isinstance(sessions.get(token_hash), dict):
                updated_sess = dict(sessions[token_hash])
                updated_sess["username"] = entry["username"]
                updated_sess["server"] = entry["server"]
                sessions[token_hash] = updated_sess
                self._portal_save_sessions(sessions)
            user_payload = self._portal_user_payload(
                {**entry, "mini_link_id": fresh_session.get("mini_link_id")}
            )
            logger.info(
                f"已登录门户用户 {openid} 已凭邀请码 {invite_code} 直连注册 Emby 账号 {entry['username']}（{entry['server']}）"
            )

        await asyncio.to_thread(
            self._notify_direct_emby_register, created, invite_code, channel="微信小程序「我的」页"
        )
        return self._portal_ok(
            {
                "user": user_payload,
                "emby_url": str(getattr(self, "_emby_public_url", "") or "").strip(),
            },
            f"Emby 账号 {created['username']} 注册成功",
        )

    async def api_portal_emby_bind(self, request: Request) -> Response:
        """在门户「我的」页通过 Emby 账号密码实时核验并绑定当前用户。"""
        self._ensure_state()
        if not self._enabled:
            return self._portal_error("插件未启用", 503)
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        assert session is not None
        openid = str(session.get("openid") or "").strip()
        rate_key = f"emby_bind:{openid}"
        if self._portal_login_blocked(rate_key):
            return self._portal_error("验证失败次数过多，请稍后再试", 429)

        body = await self._portal_read_json(request)
        username = str(body.get("username") or "").strip()
        raw_password = body.get("password")
        password = "" if raw_password is None else str(raw_password)
        server_name = str(body.get("server") or "").strip()
        if not username:
            return self._portal_error("请输入 Emby 用户名", 400)
        if len(username) > 128 or len(password) > 256:
            return self._portal_error("用户名或密码长度超出限制", 400)

        verified, err_msg, err_status = await asyncio.to_thread(
            self._authenticate_emby_account, username, password, server_name
        )
        if verified is None:
            if err_status in (401, 422):
                self._portal_record_login_failure(rate_key)
            return self._portal_error(err_msg or "Emby 账号验证失败", err_status)

        self._portal_clear_login_failures(rate_key)
        with self._lock:
            fresh_session, fresh_error = self._portal_check_session(request)
            if fresh_error is not None or fresh_session is None:
                return fresh_error or self._portal_error("登录已失效，请重新登录", 401)
            stored = self.get_data("emby_identities")
            identities: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
            entry: Dict[str, Any] = {
                "openid": openid,
                "username": verified["username"],
                "server": verified["server"],
                "emby_user_id": verified["emby_user_id"],
                "avatar_tag": verified["avatar_tag"],
                "avatar_url": verified["avatar_url"],
                "source": "manual",
                "linked_at": int(time.time()),
            }
            identities[openid] = entry
            self.save_data("emby_identities", identities)
            self._emby_linked_openids = {
                str(key)
                for key, item in identities.items()
                if key and isinstance(item, dict) and item.get("username")
            }
            sessions = self._portal_load_sessions()
            token_hash = str(fresh_session.get("token_hash") or "")
            if token_hash and isinstance(sessions.get(token_hash), dict):
                updated_sess = dict(sessions[token_hash])
                updated_sess["username"] = entry["username"]
                updated_sess["server"] = entry["server"]
                sessions[token_hash] = updated_sess
                self._portal_save_sessions(sessions)
            logger.info(
                f"门户用户 {openid} 已验证并绑定 Emby 账号 {entry['username']}（{entry['server']}，avatar={'yes' if entry.get('avatar_url') else 'no'}）"
            )
            payload = self._portal_user_payload(
                {**entry, "mini_link_id": fresh_session.get("mini_link_id"), "is_admin": bool(verified.get("is_admin"))}
            )
        return self._portal_ok(payload, f"已绑定 Emby 账号 {entry['username']}")

    async def api_portal_admin_users(self, request: Request) -> Response:
        """管理中心：列出 Emby 用户并与门户绑定/微信关联状态聚合。"""
        admin_session, error = await self._portal_require_admin(request)
        if error is not None or admin_session is None:
            return error or self._portal_error("需要管理员权限", 403)

        preferred_server = str(
            request.query_params.get("server") or admin_session.get("server") or ""
        ).strip()
        query = str(request.query_params.get("q") or "").strip().lower()

        target, target_err = self._select_emby_admin_target(preferred_server)
        if target is None:
            return self._portal_error(target_err or "未配置带 API Key 的 Emby 服务器", 503)

        _base, users_list, err_msg, err_status = await asyncio.to_thread(
            self._emby_fetch_users, target
        )
        if users_list is None:
            return self._portal_error(err_msg or "获取 Emby 用户列表失败", err_status)

        with self._lock:
            stored_identities = self.get_data("emby_identities")
            identities: Dict[str, Any] = (
                dict(stored_identities) if isinstance(stored_identities, dict) else {}
            )
            mini_links = self._mini_links()

        server_name = target["name"]
        by_uid: Dict[str, Tuple[str, Dict[str, Any]]] = {}
        by_name: Dict[str, Tuple[str, Dict[str, Any]]] = {}
        for oid, item in identities.items():
            if not oid or not isinstance(item, dict):
                continue
            item_srv = str(item.get("server") or "").strip()
            if item_srv and item_srv.lower() != server_name.lower():
                continue
            item_uid = str(item.get("emby_user_id") or "").strip()
            item_name = str(item.get("username") or "").strip().lower()
            if item_uid:
                by_uid[item_uid] = (str(oid), item)
            if item_name:
                by_name[item_name] = (str(oid), item)

        items: List[Dict[str, Any]] = []
        total = 0
        active_count = 0
        disabled_count = 0
        admin_count = 0
        linked_count = 0

        for u in users_list:
            uid = str(u.get("Id") or "").strip()
            uname = str(u.get("Name") or "").strip()
            if not uid or not uname:
                continue
            policy = u.get("Policy") if isinstance(u.get("Policy"), dict) else {}
            is_admin = bool(policy.get("IsAdministrator"))
            is_disabled = bool(policy.get("IsDisabled"))
            last_activity = str(
                u.get("LastActivityDate") or u.get("LastLoginDate") or ""
            ).strip()

            linked = by_uid.get(uid) or by_name.get(uname.lower())
            openid = linked[0] if linked else ""
            source = str(linked[1].get("source") or "wizarr").strip() if linked else ""
            portal_linked = bool(linked)
            wechat_linked = bool(openid and openid in mini_links)
            matched_oids = {openid} if openid else set()
            is_self = self._is_same_admin_target(
                admin_session,
                target_user_id=uid,
                target_username=uname,
                target_server=server_name,
                matched_openids=matched_oids,
            )

            total += 1
            if is_disabled:
                disabled_count += 1
            else:
                active_count += 1
            if is_admin:
                admin_count += 1
            if portal_linked or wechat_linked:
                linked_count += 1

            if query:
                haystack = f"{uname} {openid} {source}".lower()
                if query not in haystack:
                    continue

            items.append(
                {
                    "id": uid,
                    "username": uname,
                    "server": server_name,
                    "is_admin": is_admin,
                    "is_disabled": is_disabled,
                    "last_activity": last_activity,
                    "portal_linked": portal_linked,
                    "wechat_linked": wechat_linked,
                    "openid": openid,
                    "source": source,
                    "is_self": is_self,
                }
            )

        items.sort(
            key=lambda x: (
                0 if x["is_admin"] else (1 if not x["is_disabled"] else 2),
                str(x["username"]).lower(),
            )
        )
        servers = [t["name"] for t in self._portal_emby_auth_targets() if t.get("apikey")]
        return self._portal_ok(
            {
                "server": server_name,
                "servers": servers,
                "stats": {
                    "total": total,
                    "active": active_count,
                    "disabled": disabled_count,
                    "admin": admin_count,
                    "linked": linked_count,
                },
                "items": items,
            }
        )

    async def api_portal_admin_user_toggle(self, request: Request) -> Response:
        """管理中心：启用或禁用非管理员 Emby 用户，禁用时立即踢下线。"""
        admin_session, error = await self._portal_require_admin(request)
        if error is not None or admin_session is None:
            return error or self._portal_error("需要管理员权限", 403)

        body = await self._portal_read_json(request)
        user_id = str(body.get("user_id") or "").strip()
        if not user_id:
            return self._portal_error("缺少目标用户 ID", 400)
        if "disabled" not in body or not isinstance(body.get("disabled"), bool):
            return self._portal_error("请明确指定 disabled 状态", 400)
        target_disabled = bool(body.get("disabled"))
        preferred_server = str(
            body.get("server") or admin_session.get("server") or ""
        ).strip()

        target, target_err = self._select_emby_admin_target(preferred_server)
        if target is None:
            return self._portal_error(target_err or "未配置带 API Key 的 Emby 服务器", 503)

        base_url, user_obj, err_msg, err_status = await asyncio.to_thread(
            self._emby_fetch_user_detail, target, user_id
        )
        if user_obj is None or not base_url:
            return self._portal_error(err_msg or "未找到该 Emby 用户", err_status)

        uname = str(user_obj.get("Name") or user_id).strip()
        policy = dict(user_obj.get("Policy") or {}) if isinstance(user_obj.get("Policy"), dict) else {}
        matched = self._find_matching_portal_openids(
            emby_user_id=user_id, username=uname, server=target["name"]
        )
        matched_oids = {oid for oid, _ in matched}
        if self._is_same_admin_target(
            admin_session,
            target_user_id=user_id,
            target_username=uname,
            target_server=target["name"],
            matched_openids=matched_oids,
        ):
            return self._portal_error("不能禁用或修改当前登录管理员自身状态", 403)
        if bool(policy.get("IsAdministrator")):
            return self._portal_error("出于安全保护，不允许在小程序中禁用其他管理员账号", 403)

        policy["IsDisabled"] = target_disabled
        headers = {
            "Accept": "application/json",
            "Content-Type": "application/json",
            "X-Emby-Token": target["apikey"],
        }

        def _apply_policy() -> Tuple[bool, str, int]:
            try:
                res = RequestUtils(headers=headers, timeout=10).post_res(
                    f"{base_url}/Users/{quote(user_id, safe='')}/Policy",
                    json=policy,
                    allow_redirects=False,
                )
            except Exception as exc:
                logger.warning(f"更新 Emby 用户 {uname} 启停状态失败：{exc}")
                return False, "连接 Emby 服务器失败，请稍后重试", 502
            status = int(getattr(res, "status_code", 0) or 0) if res is not None else 0
            if status not in (200, 204):
                return False, f"更新用户状态失败（HTTP {status or '无响应'}）", 502
            return True, "", 200

        ok, perr, pstatus = await asyncio.to_thread(_apply_policy)
        if not ok:
            return self._portal_error(perr, pstatus)

        revoked = 0
        if target_disabled and matched_oids:
            revoked = self._portal_revoke_user_sessions(matched_oids)
        logger.info(
            f"管理员 {admin_session.get('username')} 已{'禁用' if target_disabled else '启用'} Emby 用户 {uname}（revoked_sessions={revoked}）"
        )
        msg = f"已禁用用户 {uname}" if target_disabled else f"已重新启用用户 {uname}"
        return self._portal_ok(
            {"id": user_id, "username": uname, "is_disabled": target_disabled, "sessions_revoked": revoked},
            msg,
        )

    async def api_portal_admin_user_password(self, request: Request) -> Response:
        """管理中心：重置非管理员 Emby 用户密码。"""
        admin_session, error = await self._portal_require_admin(request)
        if error is not None or admin_session is None:
            return error or self._portal_error("需要管理员权限", 403)

        body = await self._portal_read_json(request)
        user_id = str(body.get("user_id") or "").strip()
        password = "" if body.get("password") is None else str(body.get("password"))
        if not user_id:
            return self._portal_error("缺少目标用户 ID", 400)
        if not (self.DIRECT_EMBY_PASS_MIN_LEN <= len(password) <= self.DIRECT_EMBY_PASS_MAX_LEN):
            return self._portal_error(
                f"新密码长度需为 {self.DIRECT_EMBY_PASS_MIN_LEN}-{self.DIRECT_EMBY_PASS_MAX_LEN} 位",
                400,
            )
        if "\x00" in password:
            return self._portal_error("密码包含无效字符", 400)

        preferred_server = str(
            body.get("server") or admin_session.get("server") or ""
        ).strip()
        target, target_err = self._select_emby_admin_target(preferred_server)
        if target is None:
            return self._portal_error(target_err or "未配置带 API Key 的 Emby 服务器", 503)

        base_url, user_obj, err_msg, err_status = await asyncio.to_thread(
            self._emby_fetch_user_detail, target, user_id
        )
        if user_obj is None or not base_url:
            return self._portal_error(err_msg or "未找到该 Emby 用户", err_status)

        uname = str(user_obj.get("Name") or user_id).strip()
        policy = user_obj.get("Policy") if isinstance(user_obj.get("Policy"), dict) else {}
        matched = self._find_matching_portal_openids(
            emby_user_id=user_id, username=uname, server=target["name"]
        )
        matched_oids = {oid for oid, _ in matched}
        if self._is_same_admin_target(
            admin_session,
            target_user_id=user_id,
            target_username=uname,
            target_server=target["name"],
            matched_openids=matched_oids,
        ):
            return self._portal_error("请在 Emby 后台修改管理员自身密码", 403)
        if bool(policy.get("IsAdministrator")):
            return self._portal_error("出于安全保护，不允许在小程序中重置其他管理员密码", 403)

        headers = {
            "Accept": "application/json",
            "Content-Type": "application/json",
            "X-Emby-Token": target["apikey"],
        }
        pw_url = f"{base_url}/Users/{quote(user_id, safe='')}/Password"

        def _reset_password() -> Tuple[bool, str, int]:
            # 先以管理员 API Key 清空旧密码，再写入新密码（兼容 Emby 4.7+/4.8+ 与 Jellyfin）
            try:
                reset_res = RequestUtils(headers=headers, timeout=10).post_res(
                    pw_url,
                    json={"Id": user_id, "ResetPassword": True},
                    allow_redirects=False,
                )
            except Exception as exc:
                logger.warning(f"清空 Emby 用户 {uname} 旧密码失败：{exc}")
                return False, "连接 Emby 服务器失败，请稍后重试", 502
            reset_status = int(getattr(reset_res, "status_code", 0) or 0) if reset_res is not None else 0
            if reset_status not in (200, 204):
                return False, f"重置密码失败（HTTP {reset_status or '无响应'}）", 502

            try:
                set_res = RequestUtils(headers=headers, timeout=10).post_res(
                    pw_url,
                    json={"Id": user_id, "CurrentPw": "", "NewPw": password, "ResetPassword": False},
                    allow_redirects=False,
                )
            except Exception as exc:
                logger.warning(f"设置 Emby 用户 {uname} 新密码失败：{exc}")
                return False, "设置新密码时连接 Emby 失败，请重试", 502
            set_status = int(getattr(set_res, "status_code", 0) or 0) if set_res is not None else 0
            if set_status not in (200, 204):
                return False, f"设置新密码失败（HTTP {set_status or '无响应'}）", 502
            return True, "", 200

        ok, perr, pstatus = await asyncio.to_thread(_reset_password)
        if not ok:
            return self._portal_error(perr, pstatus)

        logger.info(f"管理员 {admin_session.get('username')} 已重置 Emby 用户 {uname} 的密码")
        return self._portal_ok({"id": user_id, "username": uname, "reset": True}, f"已重置 {uname} 的密码")

    async def api_portal_admin_user_delete(self, request: Request) -> Response:
        """管理中心：删除非管理员 Emby 用户并清理门户绑定、微信关联与活动会话。"""
        admin_session, error = await self._portal_require_admin(request)
        if error is not None or admin_session is None:
            return error or self._portal_error("需要管理员权限", 403)

        body = await self._portal_read_json(request)
        user_id = str(body.get("user_id") or "").strip()
        if not user_id:
            return self._portal_error("缺少目标用户 ID", 400)

        preferred_server = str(
            body.get("server") or admin_session.get("server") or ""
        ).strip()
        target, target_err = self._select_emby_admin_target(preferred_server)
        if target is None:
            return self._portal_error(target_err or "未配置带 API Key 的 Emby 服务器", 503)

        base_url, user_obj, err_msg, err_status = await asyncio.to_thread(
            self._emby_fetch_user_detail, target, user_id
        )
        if user_obj is None or not base_url:
            return self._portal_error(err_msg or "未找到该 Emby 用户", err_status)

        uname = str(user_obj.get("Name") or user_id).strip()
        policy = user_obj.get("Policy") if isinstance(user_obj.get("Policy"), dict) else {}
        matched = self._find_matching_portal_openids(
            emby_user_id=user_id, username=uname, server=target["name"]
        )
        matched_oids = {oid for oid, _ in matched}
        if self._is_same_admin_target(
            admin_session,
            target_user_id=user_id,
            target_username=uname,
            target_server=target["name"],
            matched_openids=matched_oids,
        ):
            return self._portal_error("不能删除当前登录管理员自身账号", 403)
        if bool(policy.get("IsAdministrator")):
            return self._portal_error("出于安全保护，不允许在小程序中删除其他管理员账号", 403)

        headers = {
            "Accept": "application/json",
            "X-Emby-Token": target["apikey"],
        }

        def _delete_user() -> Tuple[bool, str, int]:
            try:
                res = RequestUtils(headers=headers, timeout=10).delete_res(
                    f"{base_url}/Users/{quote(user_id, safe='')}",
                    allow_redirects=False,
                )
            except Exception as exc:
                logger.warning(f"删除 Emby 用户 {uname} 失败：{exc}")
                return False, "连接 Emby 服务器失败，请稍后重试", 502
            status = int(getattr(res, "status_code", 0) or 0) if res is not None else 0
            if status not in (200, 204):
                return False, f"删除 Emby 用户失败（HTTP {status or '无响应'}）", 502
            return True, "", 200

        ok, derr, dstatus = await asyncio.to_thread(_delete_user)
        if not ok:
            return self._portal_error(derr, dstatus)

        # 同步清理该用户的门户 Emby 绑定、小程序微信关联与活动会话
        with self._lock:
            stored = self.get_data("emby_identities")
            identities: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
            identities_changed = False
            for oid in matched_oids:
                if identities.pop(oid, None) is not None:
                    identities_changed = True
            if identities_changed:
                self.save_data("emby_identities", identities)
                self._emby_linked_openids = {
                    str(key)
                    for key, item in identities.items()
                    if key and isinstance(item, dict) and item.get("username")
                }
            links = self._mini_links()
            links_changed = False
            for oid in matched_oids:
                if links.pop(oid, None) is not None:
                    links_changed = True
            if links_changed:
                self.save_data("portal_mini_links", links)
        revoked = self._portal_revoke_user_sessions(matched_oids)
        logger.info(
            f"管理员 {admin_session.get('username')} 已删除 Emby 用户 {uname}（清理绑定={len(matched_oids)}，撤销会话={revoked}）"
        )
        return self._portal_ok(
            {"id": user_id, "username": uname, "deleted": True, "sessions_revoked": revoked},
            f"已删除用户 {uname}",
        )

    async def api_portal_admin_user_unlink(self, request: Request) -> Response:
        """管理中心：解除指定用户的小程序微信关联并踢下线（保留 Emby 账号）。"""
        admin_session, error = await self._portal_require_admin(request)
        if error is not None or admin_session is None:
            return error or self._portal_error("需要管理员权限", 403)

        body = await self._portal_read_json(request)
        user_id = str(body.get("user_id") or "").strip()
        username = str(body.get("username") or "").strip()
        raw_openid = str(body.get("openid") or "").strip()
        server_name = str(body.get("server") or admin_session.get("server") or "").strip()

        matched = self._find_matching_portal_openids(
            emby_user_id=user_id, username=username, server=server_name
        )
        target_oids: Set[str] = {oid for oid, _ in matched}
        if raw_openid:
            target_oids.add(raw_openid)
        if not target_oids:
            return self._portal_error("该用户尚未关联小程序微信登录", 404)

        if self._is_same_admin_target(
            admin_session,
            target_user_id=user_id,
            target_username=username,
            target_server=server_name,
            matched_openids=target_oids,
        ):
            return self._portal_error("不能在管理中心解绑当前登录管理员自身", 403)

        unlinked_count = 0
        with self._lock:
            links = self._mini_links()
            for oid in target_oids:
                if links.pop(oid, None) is not None:
                    unlinked_count += 1
            if unlinked_count > 0:
                self.save_data("portal_mini_links", links)
        revoked = self._portal_revoke_user_sessions(target_oids)
        logger.info(
            f"管理员 {admin_session.get('username')} 已解绑并踢下线用户（unlinked={unlinked_count}, sessions={revoked}）"
        )
        return self._portal_ok(
            {"unlinked": unlinked_count > 0 or revoked > 0, "unlinked_count": unlinked_count, "sessions_revoked": revoked},
            f"已解除微信关联并使 {revoked} 个会话下线" if revoked > 0 else "已解除小程序微信关联",
        )

    async def api_portal_admin_user_bind(self, request: Request) -> Response:
        """管理中心：按公众号 OpenID 直接绑定、更换或清除普通 Emby 用户的微信绑定关系。"""
        admin_session, error = await self._portal_require_admin(request)
        if error is not None or admin_session is None:
            return error or self._portal_error("需要管理员权限", 403)

        body = await self._portal_read_json(request)
        user_id = str(body.get("user_id") or "").strip()
        raw_openid = str(body.get("openid") or "").strip()
        clear_bind = bool(body.get("clear", False))
        preferred_server = str(body.get("server") or admin_session.get("server") or "").strip()

        if not user_id:
            return self._portal_error("缺少目标用户 ID", 400)

        target, target_err = self._select_emby_admin_target(preferred_server)
        if target is None:
            return self._portal_error(target_err or "未配置带 API Key 的 Emby 服务器", 503)

        _base, user_detail, err_msg, err_status = await asyncio.to_thread(
            self._emby_fetch_user_detail, target, user_id
        )
        if user_detail is None:
            return self._portal_error(err_msg or "获取目标 Emby 用户失败", err_status)

        policy = user_detail.get("Policy") if isinstance(user_detail.get("Policy"), dict) else {}
        uname = str(user_detail.get("Name") or user_id).strip()
        server_name = target["name"]
        primary_image_tag = str(user_detail.get("PrimaryImageTag") or "").strip()

        if bool(policy.get("IsAdministrator")):
            return self._portal_error("为保护管理员账号安全，不能在管理中心更改管理员的 OpenID 绑定", 403)

        matched = self._find_matching_portal_openids(
            emby_user_id=user_id, username=uname, server=server_name
        )
        matched_oids: Set[str] = {oid for oid, _ in matched}
        if self._is_same_admin_target(
            admin_session,
            target_user_id=user_id,
            target_username=uname,
            target_server=server_name,
            matched_openids=matched_oids,
        ):
            return self._portal_error("不能在管理中心更改当前登录管理员自身的绑定关系", 403)

        admin_oid = str(admin_session.get("openid") or "").strip()

        if clear_bind:
            if not matched_oids:
                return self._portal_ok(
                    {"bound": False, "cleared": False, "user_id": user_id, "username": uname},
                    f"{uname} 当前未绑定任何 OpenID",
                )
            with self._lock:
                stored = self.get_data("emby_identities")
                identities: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
                id_changed = False
                for oid in matched_oids:
                    if identities.pop(oid, None) is not None:
                        id_changed = True
                if id_changed:
                    self.save_data("emby_identities", identities)

                links = self._mini_links()
                links_changed = False
                for oid in matched_oids:
                    if links.pop(oid, None) is not None:
                        links_changed = True
                if links_changed:
                    self.save_data("portal_mini_links", links)

                if isinstance(getattr(self, "_portal_admin_cache", None), dict):
                    for oid in matched_oids:
                        self._portal_admin_cache.pop(oid, None)

            revoked = self._portal_revoke_user_sessions(matched_oids)
            logger.info(
                f"管理员 {admin_session.get('username')} 已清除 {uname} 的 OpenID 绑定（openids={len(matched_oids)}, sessions={revoked}）"
            )
            return self._portal_ok(
                {
                    "bound": False,
                    "cleared": True,
                    "user_id": user_id,
                    "username": uname,
                    "sessions_revoked": revoked,
                },
                f"已清除 {uname} 的 OpenID 绑定",
            )

        if not raw_openid:
            return self._portal_error("请输入公众号 OpenID", 400)
        if len(raw_openid) < 4 or len(raw_openid) > 128 or any(ch.isspace() for ch in raw_openid):
            return self._portal_error("公众号 OpenID 格式无效（需 4-128 位且不含空格）", 400)
        if raw_openid.lower().startswith("mini:"):
            return self._portal_error("请输入公众号 OpenID，不能使用内部 mini: 标识", 400)
        if admin_oid and raw_openid == admin_oid:
            return self._portal_error("不能将当前管理员自己的 OpenID 绑定到其他用户", 403)

        old_oids: Set[str] = set()
        migrated_wechat = False
        wechat_linked = False
        now = int(time.time())

        with self._lock:
            stored = self.get_data("emby_identities")
            identities = dict(stored) if isinstance(stored, dict) else {}
            links = self._mini_links()
            links_changed = False

            existing_for_oid = identities.get(raw_openid)
            if isinstance(existing_for_oid, dict):
                ex_uid = str(existing_for_oid.get("emby_user_id") or "").strip()
                ex_name = str(existing_for_oid.get("username") or "").strip()
                ex_srv = str(existing_for_oid.get("server") or "").strip()
                same_srv = (not ex_srv) or (ex_srv.lower() == server_name.lower())
                same_user = same_srv and (
                    (ex_uid and ex_uid == user_id)
                    or (ex_name and ex_name.lower() == uname.lower())
                )
                if not same_user:
                    other_label = ex_name or ex_uid or "其他账号"
                    return self._portal_error(
                        f"该 OpenID 已绑定 Emby 用户「{other_label}」，请先清除原绑定后再操作",
                        409,
                    )

            for oid, entry in list(identities.items()):
                if oid == raw_openid or not isinstance(entry, dict):
                    continue
                entry_srv = str(entry.get("server") or "").strip()
                if entry_srv and entry_srv.lower() != server_name.lower():
                    continue
                entry_uid = str(entry.get("emby_user_id") or "").strip()
                entry_name = str(entry.get("username") or "").strip().lower()
                if (entry_uid and entry_uid == user_id) or (entry_name and entry_name == uname.lower()):
                    old_oids.add(oid)
                    identities.pop(oid, None)

            for old_oid in old_oids:
                if old_oid.startswith("mini:") and old_oid in links and raw_openid not in links:
                    links[raw_openid] = links.pop(old_oid)
                    links_changed = True
                    migrated_wechat = True
                    sub_store = self._load_user_subscriptions_store()
                    old_subs = sub_store.pop(old_oid, None)
                    if isinstance(old_subs, dict) and old_subs:
                        merged_subs = dict(old_subs)
                        if isinstance(sub_store.get(raw_openid), dict):
                            merged_subs.update(sub_store[raw_openid])
                        sub_store[raw_openid] = merged_subs
                        self._save_user_subscriptions_store(sub_store)

            identities[raw_openid] = {
                "openid": raw_openid,
                "username": uname,
                "server": server_name,
                "emby_user_id": user_id,
                "avatar_tag": primary_image_tag,
                "avatar_url": "",
                "source": "admin_bind",
                "linked_at": now,
            }
            self.save_data("emby_identities", identities)
            if links_changed:
                self.save_data("portal_mini_links", links)

            wechat_linked = raw_openid in links

            # 若该 OpenID 已有活跃门户会话（如白名单提前登录），同步刷新会话中的 Emby 身份
            sessions = self._portal_load_sessions()
            sessions_changed = False
            for s_entry in sessions.values():
                if not isinstance(s_entry, dict):
                    continue
                if str(s_entry.get("openid") or "").strip() == raw_openid:
                    s_entry["username"] = uname
                    s_entry["server"] = server_name
                    s_entry["emby_user_id"] = user_id
                    s_entry["source"] = "admin_bind"
                    s_entry["avatar_tag"] = primary_image_tag
                    s_entry["whitelist"] = False
                    sessions_changed = True
            if sessions_changed:
                self._portal_save_sessions(sessions)

            if isinstance(getattr(self, "_portal_admin_cache", None), dict):
                self._portal_admin_cache.pop(raw_openid, None)
                for oid in old_oids:
                    self._portal_admin_cache.pop(oid, None)

        if old_oids:
            self._portal_revoke_user_sessions(old_oids)

        logger.info(
            f"管理员 {admin_session.get('username')} 已将 Emby 用户 {uname} 绑定至公众号 OpenID（wechat_linked={wechat_linked}, migrated={migrated_wechat}）"
        )
        if migrated_wechat:
            msg = f"已绑定 {uname} 至公众号 OpenID，并自动迁移原有小程序微信关联"
        elif wechat_linked:
            msg = f"已绑定 {uname} 至公众号 OpenID，且已连通小程序微信"
        else:
            msg = f"已绑定 {uname} 至公众号 OpenID；用户在公众号发「绑定」即可连通小程序"
        return self._portal_ok(
            {
                "bound": True,
                "user_id": user_id,
                "username": uname,
                "server": server_name,
                "openid": raw_openid,
                "wechat_linked": wechat_linked,
                "migrated_wechat": migrated_wechat,
            },
            msg,
        )

    async def api_portal_admin_invites(self, request: Request) -> Response:
        """管理中心：列出一次性 Emby 注册邀请码与统计信息。"""
        _admin_session, error = await self._portal_require_admin(request)
        if error is not None:
            return error

        invites = self._load_register_invites()
        items: List[Dict[str, Any]] = []
        unused_count = 0
        used_count = 0
        for entry in invites.values():
            status = "unused" if str(entry.get("status") or "") == "unused" else "used"
            if status == "unused":
                unused_count += 1
            else:
                used_count += 1
            items.append(
                {
                    "code": str(entry.get("code") or ""),
                    "status": status,
                    "source": str(entry.get("source") or "generated"),
                    "created_at": int(entry.get("created_at") or 0),
                    "used_at": int(entry.get("used_at") or 0),
                    "used_by": str(entry.get("used_by") or ""),
                    "server": str(entry.get("server") or ""),
                }
            )
        items.sort(
            key=lambda x: (
                0 if x["status"] == "unused" else 1,
                -(x["created_at"] if x["status"] == "unused" else (x["used_at"] or x["created_at"])),
                x["code"],
            )
        )
        return self._portal_ok(
            {
                "stats": {
                    "total": len(items),
                    "unused": unused_count,
                    "used": used_count,
                },
                "items": items,
            }
        )

    async def api_portal_admin_invites_create(self, request: Request) -> Response:
        """管理中心：批量生成 1-20 个一次性 Emby 注册邀请码。"""
        admin_session, error = await self._portal_require_admin(request)
        if error is not None or admin_session is None:
            return error or self._portal_error("需要管理员权限", 403)

        body = await self._portal_read_json(request)
        try:
            count = int(body.get("count", 1))
        except (TypeError, ValueError):
            count = 1
        count = max(1, min(self.INVITE_CODE_MAX_BATCH, count))
        codes = self._create_register_invites(count)
        logger.info(
            f"管理员 {admin_session.get('username')} 在小程序管理中心生成了 {len(codes)} 个一次性邀请码"
        )
        return self._portal_ok(
            {"codes": codes, "count": len(codes)},
            f"已生成 {len(codes)} 个一次性邀请码",
        )

    async def api_portal_admin_invites_delete(self, request: Request) -> Response:
        """管理中心：删除单个未使用邀请码或清理全部已使用邀请码。"""
        admin_session, error = await self._portal_require_admin(request)
        if error is not None or admin_session is None:
            return error or self._portal_error("需要管理员权限", 403)

        body = await self._portal_read_json(request)
        clear_used = bool(body.get("clear_used"))
        code = str(body.get("code") or "").strip()
        result = self.api_invite_delete(code=code, clear_used=clear_used)
        if not result.get("success"):
            return self._portal_error(str(result.get("message") or "删除邀请码失败"), 400)
        logger.info(
            f"管理员 {admin_session.get('username')} 在小程序管理中心操作邀请码：{result.get('message')}"
        )
        return self._portal_ok(result.get("data") or {"code": code}, str(result.get("message") or "操作成功"))

    async def api_portal_emby_unbind(self, request: Request) -> Response:
        """解除当前门户用户的 Emby 账号绑定（需具备白名单保底权限）。"""
        self._ensure_state()
        if not self._enabled:
            return self._portal_error("插件未启用", 503)
        with self._lock:
            session, error = self._portal_check_session(request)
            if error is not None or session is None:
                return error or self._portal_error("登录已失效，请重新登录", 401)
            openid = str(session.get("openid") or "").strip()
            if not openid or openid not in self._openids:
                return self._portal_error(
                    "当前账号仅通过 Emby 授权访问，无法直接解绑；如需切换请使用「更换账号」",
                    400,
                )
            stored = self.get_data("emby_identities")
            identities: Dict[str, Any] = dict(stored) if isinstance(stored, dict) else {}
            removed = identities.pop(openid, None)
            if removed is not None:
                self.save_data("emby_identities", identities)
                self._emby_linked_openids = {
                    str(key)
                    for key, item in identities.items()
                    if key and isinstance(item, dict) and item.get("username")
                }
                logger.info(f"门户用户 {openid} 已解除 Emby 账号绑定")
            fallback = self._portal_identity(openid) or {
                "openid": openid,
                "username": "已授权用户",
                "server": "",
                "whitelist": True,
            }
            sessions = self._portal_load_sessions()
            token_hash = str(session.get("token_hash") or "")
            if token_hash and isinstance(sessions.get(token_hash), dict):
                updated_sess = dict(sessions[token_hash])
                updated_sess["username"] = str(fallback.get("username") or "").strip()
                updated_sess["server"] = str(fallback.get("server") or "").strip()
                sessions[token_hash] = updated_sess
                self._portal_save_sessions(sessions)
            payload = self._portal_user_payload(
                {**fallback, "mini_link_id": session.get("mini_link_id")}
            )
        return self._portal_ok(payload, "已解除 Emby 账号绑定")

    @staticmethod
    def _extract_query_items_and_total(result: Any) -> Tuple[List[Any], int]:
        """兼容对象属性与 dict 形式的 SDK 分页结果。"""
        raw_items = getattr(result, "items", None)
        if raw_items is None and isinstance(result, dict):
            raw_items = result.get("items")
        items = list(raw_items or [])
        total = getattr(result, "total", None)
        if total is None and isinstance(result, dict):
            total = result.get("total")
        try:
            total_int = int(total) if total is not None else len(items)
        except (TypeError, ValueError):
            total_int = len(items)
        return items, max(total_int, len(items))

    def _fetch_mp_subscriptions_all(self, max_items: int = 1000) -> List[Any]:
        """读取 MoviePilot 追更中订阅全集（供个人列表实时聚合与搜索标注使用）。"""
        collected: List[Any] = []
        page_num = 1
        batch_size = 200
        while len(collected) < max_items:
            result = list_subscriptions(page={"page": page_num, "count": batch_size})
            batch, total = self._extract_query_items_and_total(result)
            if not batch:
                break
            collected.extend(batch)
            if len(collected) >= total or len(batch) < batch_size:
                break
            page_num += 1
        return collected[:max_items]

    def _fetch_mp_subscription_history_all(self, max_items: int = 1000) -> List[Any]:
        """按完成时间倒序读取 MoviePilot 已入库订阅历史全集。"""
        collected: List[Any] = []
        page_num = 1
        batch_size = 200
        while len(collected) < max_items:
            result = list_subscription_history(
                page={
                    "page": page_num,
                    "count": batch_size,
                    "sort": {"field": "date", "direction": "desc"},
                }
            )
            batch, total = self._extract_query_items_and_total(result)
            if not batch:
                break
            collected.extend(batch)
            if len(collected) >= total or len(batch) < batch_size:
                break
            page_num += 1
        return collected[:max_items]

    async def api_portal_subscriptions(self, request: Request) -> Response:
        """返回 MoviePilot 当前追更中订阅列表，支持 scope=mine（我的）与 scope=all（全站）。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        openid = str((session or {}).get("openid") or "").strip()
        scope = str(request.query_params.get("scope") or "all").strip().lower()
        if scope not in {"mine", "all"}:
            scope = "all"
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
        user_entries = self._user_subscription_entries(openid)

        if scope == "mine":
            if not user_entries:
                return self._portal_ok(
                    {
                        "items": [],
                        "total": 0,
                        "page": page,
                        "count": count,
                        "scope": "mine",
                    }
                )
            try:
                all_raw = await asyncio.to_thread(self._fetch_mp_subscriptions_all)
            except Exception as err:
                logger.error(f"门户读取个人订阅列表失败：{err}")
                return self._portal_error("读取订阅列表失败，请稍后重试", 500)
            matched_pairs: List[Tuple[int, Dict[str, Any]]] = []
            for raw_item in all_raw:
                payload = self._portal_subscription_payload(raw_item)
                entry = self._match_user_subscription(
                    user_entries,
                    mtype=payload.get("type"),
                    media_source=payload.get("media_source"),
                    media_id=payload.get("media_id"),
                    season=payload.get("season"),
                    sub_id=payload.get("id"),
                    title=payload.get("name") or "",
                )
                if entry is not None:
                    payload["my_subscribed"] = True
                    matched_pairs.append((int(entry.get("created_at") or 0), payload))
            matched_pairs.sort(key=lambda pair: pair[0], reverse=True)
            total = len(matched_pairs)
            start = (page - 1) * count
            page_items = [pair[1] for pair in matched_pairs[start : start + count]]
            return self._portal_ok(
                {
                    "items": page_items,
                    "total": total,
                    "page": page,
                    "count": count,
                    "scope": "mine",
                }
            )

        try:
            result = await asyncio.to_thread(
                list_subscriptions,
                page={"page": page, "count": count},
            )
        except Exception as err:
            logger.error(f"门户读取订阅列表失败：{err}")
            return self._portal_error("读取订阅列表失败，请稍后重试", 500)
        raw_items, total = self._extract_query_items_and_total(result)
        items: List[Dict[str, Any]] = []
        for item in raw_items:
            payload = self._portal_subscription_payload(item)
            payload["my_subscribed"] = (
                self._match_user_subscription(
                    user_entries,
                    mtype=payload.get("type"),
                    media_source=payload.get("media_source"),
                    media_id=payload.get("media_id"),
                    season=payload.get("season"),
                    sub_id=payload.get("id"),
                    title=payload.get("name") or "",
                )
                is not None
            )
            items.append(payload)
        return self._portal_ok(
            {
                "items": items,
                "total": total,
                "page": page,
                "count": count,
                "scope": "all",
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
        media_id = str(data.get("media_id") or "").strip()
        if not media_id:
            if data.get("tmdb_id") not in (None, "") or data.get("tmdbid") not in (None, ""):
                media_id = str(
                    data.get("tmdb_id") if data.get("tmdb_id") not in (None, "") else data.get("tmdbid")
                ).strip()
                source = source or MediaSource.TMDB
            elif data.get("douban_id") not in (None, "") or data.get("doubanid") not in (None, ""):
                media_id = str(
                    data.get("douban_id") if data.get("douban_id") not in (None, "") else data.get("doubanid")
                ).strip()
                source = source or MediaSource.Douban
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
            "media_id": media_id or None,
            "my_subscribed": False,
        }

    async def api_portal_subscription_history(self, request: Request) -> Response:
        """返回 MoviePilot 已完成入库的订阅历史列表（按完成时间倒序），支持 scope=mine|all。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        openid = str((session or {}).get("openid") or "").strip()
        scope = str(request.query_params.get("scope") or "all").strip().lower()
        if scope not in {"mine", "all"}:
            scope = "all"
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
        user_entries = self._user_subscription_entries(openid)

        if scope == "mine":
            if not user_entries:
                return self._portal_ok(
                    {
                        "items": [],
                        "total": 0,
                        "page": page,
                        "count": count,
                        "scope": "mine",
                    }
                )
            try:
                all_raw = await asyncio.to_thread(
                    self._fetch_mp_subscription_history_all
                )
            except Exception as err:
                logger.error(f"门户读取个人已入库订阅历史失败：{err}")
                return self._portal_error("读取已入库订阅记录失败，请稍后重试", 500)
            matched_items: List[Dict[str, Any]] = []
            for raw_item in all_raw:
                payload = self._portal_subscription_history_payload(raw_item)
                entry = self._match_user_subscription(
                    user_entries,
                    mtype=payload.get("type"),
                    media_source=payload.get("media_source"),
                    media_id=payload.get("media_id"),
                    season=payload.get("season"),
                    sub_id=payload.get("id"),
                    title=payload.get("name") or "",
                )
                if entry is not None:
                    payload["my_subscribed"] = True
                    matched_items.append(payload)
            total = len(matched_items)
            start = (page - 1) * count
            return self._portal_ok(
                {
                    "items": matched_items[start : start + count],
                    "total": total,
                    "page": page,
                    "count": count,
                    "scope": "mine",
                }
            )

        try:
            result = await asyncio.to_thread(
                list_subscription_history,
                page={
                    "page": page,
                    "count": count,
                    "sort": {"field": "date", "direction": "desc"},
                },
            )
        except Exception as err:
            logger.error(f"门户读取订阅完成历史失败：{err}")
            return self._portal_error("读取已入库订阅记录失败，请稍后重试", 500)
        raw_items, total = self._extract_query_items_and_total(result)
        items: List[Dict[str, Any]] = []
        for item in raw_items:
            payload = self._portal_subscription_history_payload(item)
            payload["my_subscribed"] = (
                self._match_user_subscription(
                    user_entries,
                    mtype=payload.get("type"),
                    media_source=payload.get("media_source"),
                    media_id=payload.get("media_id"),
                    season=payload.get("season"),
                    sub_id=payload.get("id"),
                    title=payload.get("name") or "",
                )
                is not None
            )
            items.append(payload)
        return self._portal_ok(
            {
                "items": items,
                "total": total,
                "page": page,
                "count": count,
                "scope": "all",
            }
        )

    def _portal_subscription_history_payload(self, item: Any) -> Dict[str, Any]:
        """将订阅完成历史快照转换为门户展示数据。"""
        data = self._portal_dump(item)
        mtype = self._media_type(data.get("type"))
        type_label = (
            mtype.value
            if mtype is not None
            else str(self._enum_value(data.get("type")) or "未知")
        )
        source = self._media_source(data.get("media_source"))
        media_id = str(data.get("media_id") or "").strip()
        if not media_id:
            if data.get("tmdb_id") not in (None, "") or data.get("tmdbid") not in (None, ""):
                media_id = str(
                    data.get("tmdb_id") if data.get("tmdb_id") not in (None, "") else data.get("tmdbid")
                ).strip()
                source = source or MediaSource.TMDB
            elif data.get("douban_id") not in (None, "") or data.get("doubanid") not in (None, ""):
                media_id = str(
                    data.get("douban_id") if data.get("douban_id") not in (None, "") else data.get("doubanid")
                ).strip()
                source = source or MediaSource.Douban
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
            "state": "C",
            "last_update": "",
            "date": str(data.get("date") or "").strip(),
            "total_episode": data.get("total_episode"),
            "lack_episode": 0,
            "media_source": source.value if source is not None else None,
            "media_id": media_id or None,
            "my_subscribed": False,
        }

    @staticmethod
    def _has_cjk(text: str) -> bool:
        """判断文本是否已包含中文汉字。"""
        return bool(re.search(r"[\u4e00-\u9fff]", str(text or "")))

    def _remember_cn_title_cache(
        self,
        source: Optional[MediaSource],
        media_id: str,
        mtype: Optional[MediaType],
        title: str,
        overview: str = "",
    ) -> None:
        """记录已解析的影视中文标题缓存，供榜单与日历列表复用。"""
        mid = str(media_id or "").strip()
        if not mid or not title:
            return
        cache_key = (
            source.value if source is not None else "",
            mid,
            mtype.value if mtype is not None else "",
        )
        if not hasattr(self, "_portal_cn_title_cache") or not isinstance(
            self._portal_cn_title_cache, dict
        ):
            self._portal_cn_title_cache = {}
        with self._lock:
            if len(self._portal_cn_title_cache) >= 600:
                self._portal_cn_title_cache.clear()
            self._portal_cn_title_cache[cache_key] = (
                time.time(),
                {"title": title, "overview": overview},
            )

    def _localize_portal_candidates_zh(
        self, items: List[Dict[str, Any]], max_fetch: int = 8
    ) -> List[Dict[str, Any]]:
        """对榜单/日历中尚未返回中文标题的条目补全中文译名（带 24h 缓存与并发限时）。"""
        if not items:
            return items
        if not hasattr(self, "_portal_cn_title_cache") or not isinstance(
            self._portal_cn_title_cache, dict
        ):
            self._portal_cn_title_cache = {}
        now = time.time()
        ttl = 86400
        pending_by_key: Dict[Tuple[str, str, str], List[Dict[str, Any]]] = {}
        pending_meta: Dict[Tuple[str, str, str], Tuple[Optional[MediaSource], str, Optional[MediaType]]] = {}

        for item in items:
            title = str(item.get("title") or "").strip()
            if not title or self._has_cjk(title):
                continue
            mid = str(item.get("media_id") or "").strip()
            if not mid:
                continue
            source = self._media_source(item.get("media_source"))
            mtype = self._media_type(item.get("type"))
            cache_key = (
                source.value if source is not None else "",
                mid,
                mtype.value if mtype is not None else "",
            )
            cached_entry = None
            with self._lock:
                rec = self._portal_cn_title_cache.get(cache_key)
                if rec and now - rec[0] <= ttl:
                    cached_entry = rec[1]
            if cached_entry is not None:
                cn = str(cached_entry.get("title") or "").strip()
                if cn and self._has_cjk(cn):
                    item["title"] = cn
                ov = str(cached_entry.get("overview") or "").strip()
                if ov and not str(item.get("overview") or "").strip():
                    item["overview"] = ov
                continue
            if cache_key in pending_by_key:
                pending_by_key[cache_key].append(item)
            elif len(pending_by_key) < max_fetch:
                pending_by_key[cache_key] = [item]
                pending_meta[cache_key] = (source, mid, mtype)

        if not pending_by_key:
            return items

        def _resolve_one(
            key: Tuple[str, str, str],
        ) -> Tuple[Tuple[str, str, str], str, str]:
            source, mid, mtype = pending_meta[key]
            chain = MediaChain()
            media = None
            kwargs: Dict[str, Any] = {}
            if mtype is not None and mtype != MediaType.UNKNOWN:
                kwargs["mtype"] = mtype
            if source is not None and mid:
                kwargs["media_source"] = source
                kwargs["media_id"] = mid
            try:
                media = chain.recognize_media(**kwargs)
            except TypeError:
                legacy_kwargs: Dict[str, Any] = {}
                if mtype is not None and mtype != MediaType.UNKNOWN:
                    legacy_kwargs["mtype"] = mtype
                if source == MediaSource.TMDB and mid.isdigit():
                    legacy_kwargs["tmdbid"] = int(mid)
                elif source == MediaSource.Douban and mid:
                    legacy_kwargs["doubanid"] = mid
                if legacy_kwargs:
                    try:
                        media = chain.recognize_media(**legacy_kwargs)
                    except Exception:
                        media = None
            except Exception:
                media = None
            if media is None:
                return key, "", ""
            data = self._portal_dump(media)
            if not isinstance(data, dict):
                return key, "", ""
            resolved = str(data.get("title") or data.get("cn_name") or "").strip()
            overview = str(data.get("overview") or "").strip()
            return key, resolved, overview

        executor = ThreadPoolExecutor(max_workers=min(4, len(pending_by_key)))
        try:
            future_map = {
                executor.submit(_resolve_one, key): key for key in pending_by_key
            }
            deadline = time.time() + 3.0
            for fut, key in future_map.items():
                remaining = max(0.05, deadline - time.time())
                try:
                    _, resolved, overview = fut.result(timeout=remaining)
                except Exception:
                    continue
                with self._lock:
                    if len(self._portal_cn_title_cache) >= 600:
                        self._portal_cn_title_cache.clear()
                    self._portal_cn_title_cache[key] = (
                        time.time(),
                        {"title": resolved, "overview": overview},
                    )
                if resolved and self._has_cjk(resolved):
                    for target_item in pending_by_key.get(key, []):
                        target_item["title"] = resolved
                        if overview and not str(target_item.get("overview") or "").strip():
                            target_item["overview"] = overview
        finally:
            executor.shutdown(wait=False)
        return items

    def _portal_trending_candidate(
        self, raw: Any, default_type: Optional[MediaType] = None
    ) -> Optional[Dict[str, Any]]:
        """将 RecommendChain 返回的热门影视条目规整为门户 Candidate 结构。"""
        data = self._portal_dump(raw)
        if not isinstance(data, dict) or not data:
            return None
        raw_title = str(data.get("title") or data.get("name") or "").strip()
        cn_title = str(
            data.get("name_cn") or data.get("cn_name") or data.get("chinese_title") or ""
        ).strip()
        if cn_title and (not raw_title or not self._has_cjk(raw_title)):
            title = cn_title
        else:
            title = raw_title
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
        poster_raw: Any = (
            data.get("poster_path")
            or data.get("poster")
            or data.get("thumb_path")
            or data.get("cover_url")
            or data.get("cover")
            or ""
        )
        if not poster_raw:
            pic = data.get("pic")
            if isinstance(pic, dict):
                poster_raw = pic.get("normal") or pic.get("large") or pic.get("url") or ""
            elif isinstance(pic, str):
                poster_raw = pic
        if not poster_raw:
            images = data.get("images")
            if isinstance(images, dict):
                poster_raw = images.get("large") or images.get("medium") or images.get("small") or ""
        poster = str(poster_raw or "").strip()
        backdrop = str(
            data.get("backdrop_path") or data.get("backdrop") or ""
        ).strip()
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
        release_date = str(
            data.get("first_air_date") or data.get("release_date") or ""
        ).strip()
        return {
            "title": title,
            "year": year,
            "type": mtype.value if mtype is not None else "未知",
            "media_source": source.value if source is not None else "",
            "media_id": media_id,
            "number_of_seasons": number_of_seasons,
            "poster": self._portal_tmdb_image(poster, "w500") if poster else None,
            "backdrop": self._portal_tmdb_image(backdrop, "w1280") if backdrop else None,
            "overview": str(data.get("overview") or "").strip(),
            "vote": vote,
            "release_date": release_date,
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
                    break
            if len(items) >= self.PORTAL_TRENDING_LIMIT:
                break
            # 主数据源已拿到有效结果时无需再叠加回退源
            if added_this_step > 0 and not (
                category == "all" and method_name == "douban_movie_showing"
            ):
                break
        return self._localize_portal_candidates_zh(items)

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
        page = max(1, min(page, 10))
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
                    cached_items = list(cached[1])
                    return self._portal_ok(
                        {
                            "items": cached_items,
                            "category": category,
                            "page": page,
                            "has_more": bool(cached_items) and page < 10,
                        }
                    )
        items = await asyncio.to_thread(self._fetch_portal_trending, category, page)
        if items:
            with self._lock:
                self._portal_trending_cache[cache_key] = (time.time(), list(items))
        return self._portal_ok(
            {
                "items": items,
                "category": category,
                "page": page,
                "has_more": bool(items) and page < 10,
            }
        )

    @staticmethod
    def _parse_air_date(raw: Dict[str, Any]) -> Optional[date]:
        """从条目中解析精确播出/上映日期（YYYY-MM-DD）。"""
        for key in ("air_date", "first_air_date", "release_date"):
            text = str(raw.get(key) or "").strip()[:10]
            if len(text) == 10 and text[4] == "-" and text[7] == "-":
                try:
                    return datetime.strptime(text, "%Y-%m-%d").date()
                except ValueError:
                    pass
        return None

    @staticmethod
    def _parse_air_weekday(raw: Dict[str, Any]) -> Optional[int]:
        """从条目中解析播出星期（1=周一 ... 7=周日）。"""
        for key in ("air_weekday", "weekday"):
            val = raw.get(key)
            if isinstance(val, int) and 1 <= val <= 7:
                return val
            if isinstance(val, str) and val.strip().isdigit():
                num = int(val.strip())
                if 1 <= num <= 7:
                    return num
        parsed_date = WechatSubscribe._parse_air_date(raw)
        if parsed_date is not None:
            return parsed_date.isoweekday()
        return None

    @staticmethod
    def _parse_calendar_month(raw: Any, today: date) -> Tuple[int, int]:
        """解析 YYYY-MM 月份参数，非法或越界时回退当前月。"""
        text = str(raw or "").strip()
        if len(text) == 7 and text[4] == "-":
            y_str, m_str = text[:4], text[5:7]
            if y_str.isdigit() and m_str.isdigit():
                year = int(y_str)
                month = int(m_str)
                if 1 <= month <= 12 and (today.year - 1) <= year <= (today.year + 1):
                    return year, month
        return today.year, today.month

    def _annotate_calendar_user_subs(
        self, payload: Dict[str, Any], openid: str
    ) -> Dict[str, Any]:
        """按当前用户 openid 实时标注日历条目的 my_subscribed 状态，避免跨用户缓存污染。"""
        user_entries = self._user_subscription_entries(openid)

        def _clone_days(days_list: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
            cloned_days: List[Dict[str, Any]] = []
            for day in days_list:
                cloned_items: List[Dict[str, Any]] = []
                for item in day.get("items") or []:
                    entry = dict(item)
                    if user_entries:
                        matched = self._match_user_subscription(
                            user_entries,
                            mtype=entry.get("type"),
                            media_source=entry.get("media_source"),
                            media_id=entry.get("media_id"),
                            season=entry.get("season"),
                            title=entry.get("title") or "",
                        )
                        entry["my_subscribed"] = matched is not None
                    else:
                        entry["my_subscribed"] = False
                    cloned_items.append(entry)
                day_copy = dict(day)
                day_copy["items"] = cloned_items
                cloned_days.append(day_copy)
            return cloned_days

        result = dict(payload)
        result["days"] = _clone_days(payload.get("days") or [])
        result["month_days"] = _clone_days(payload.get("month_days") or [])
        return result

    @classmethod
    def _extract_sub_tmdb_id(
        cls, raw_data: Dict[str, Any], sub_payload: Dict[str, Any]
    ) -> Optional[int]:
        """从订阅原始快照或规整字段中提取数字 TMDB ID（兼容 V3 themoviedb 与旧版 tmdbid）。"""
        for key in ("tmdb_id", "tmdbid"):
            val = raw_data.get(key)
            if val not in (None, ""):
                s = str(val).strip()
                if s.isdigit() and int(s) > 0:
                    return int(s)
        sub_mid = str(
            sub_payload.get("media_id") or raw_data.get("media_id") or ""
        ).strip()
        raw_src = sub_payload.get("media_source") or raw_data.get("media_source")
        parsed_src = cls._media_source(raw_src)
        raw_src_str = str(cls._enum_value(raw_src) or "").strip().lower()
        if sub_mid.isdigit() and int(sub_mid) > 0 and (
            parsed_src == MediaSource.TMDB
            or (parsed_src is None and raw_src_str in ("", "tmdb", "themoviedb"))
        ):
            return int(sub_mid)
        return None

    @staticmethod
    def _earliest_digital_release_date(release_dates: Any) -> str:
        """从 TMDB release_dates 中选取最早的数字发行日（type == 4，YYYY-MM-DD）。"""
        if not isinstance(release_dates, list):
            return ""
        dates: List[date] = []
        for rel in release_dates:
            if not isinstance(rel, dict) or rel.get("type") != 4:
                continue
            raw_dt = rel.get("date")
            if not isinstance(raw_dt, str) or not raw_dt.strip():
                continue
            text = raw_dt.strip()[:10]
            if len(text) == 10 and text[4] == "-" and text[7] == "-":
                try:
                    dates.append(datetime.strptime(text, "%Y-%m-%d").date())
                except ValueError:
                    continue
        return min(dates).isoformat() if dates else ""

    @staticmethod
    def _format_episode_range(season: int, ep_nums: List[int]) -> str:
        """将同一剧集同一天播出的多集格式化为 SxExx 或 SxExx-Exx。"""
        cleaned = sorted({int(n) for n in ep_nums if isinstance(n, int) and n > 0})
        if not cleaned:
            return ""
        if len(cleaned) == 1:
            return f"S{season}E{cleaned[0]:02d}"
        if cleaned[-1] - cleaned[0] == len(cleaned) - 1:
            return f"S{season}E{cleaned[0]:02d}-E{cleaned[-1]:02d}"
        return f"S{season}" + "/".join(f"E{n:02d}" for n in cleaned[:3])

    def _call_tmdb_episodes(
        self,
        ep_fn: Any,
        tmdb_id: int,
        season: int,
        episode_group: Optional[str] = None,
    ) -> Any:
        """兼容带或不带 episode_group 参数的 tmdb_episodes 调用。"""
        if episode_group:
            try:
                return ep_fn(
                    tmdbid=tmdb_id, season=season, episode_group=episode_group
                )
            except TypeError:
                return ep_fn(tmdbid=tmdb_id, season=season)
        return ep_fn(tmdbid=tmdb_id, season=season)

    def _fetch_calendar_sub_episodes(
        self,
        media_chain: Any,
        tmdb_chain: Any,
        tmdb_id: Optional[int],
        season: int,
        force: bool = False,
        episode_group: Optional[str] = None,
        media_source: Optional[MediaSource] = None,
        media_id: str = "",
    ) -> List[Dict[str, Any]]:
        """兼容 MediaChain 与 TmdbChain 拉取订阅单季分集播出日期（支持剧集组与非 TMDB 订阅反查）。"""
        if not hasattr(self, "_portal_calendar_ep_cache") or not isinstance(
            self._portal_calendar_ep_cache, dict
        ):
            self._portal_calendar_ep_cache = {}
        ep_group = str(episode_group or "").strip() or None
        src_key = media_source.value if media_source is not None else ""
        cache_key = (
            int(tmdb_id or 0),
            src_key,
            str(media_id or "").strip(),
            int(season),
            ep_group or "",
        )
        now = time.time()
        if not force:
            with self._lock:
                cached = self._portal_calendar_ep_cache.get(cache_key)
                if cached:
                    ttl = 1800.0 if cached[1] else 120.0
                    if now - cached[0] <= ttl:
                        return cached[1]
        resolved_tmdb_id = int(tmdb_id) if tmdb_id is not None and int(tmdb_id) > 0 else None
        # 0) 豆瓣 / Bangumi 等非 TMDB 订阅通过 MediaChain.recognize_media 反查 TMDB ID
        if resolved_tmdb_id is None and media_source is not None and media_id:
            rec_fn = getattr(media_chain, "recognize_media", None)
            if callable(rec_fn):
                try:
                    rec_kwargs: Dict[str, Any] = {
                        "media_source": media_source,
                        "media_id": str(media_id).strip(),
                        "mtype": MediaType.TV,
                    }
                    if ep_group:
                        rec_kwargs["episode_group"] = ep_group
                    try:
                        media = rec_fn(**rec_kwargs)
                    except TypeError:
                        rec_kwargs.pop("episode_group", None)
                        media = rec_fn(**rec_kwargs)
                    dumped = self._portal_dump(media)
                    if isinstance(dumped, dict):
                        raw_tid = dumped.get("tmdb_id") or dumped.get("tmdbid")
                        if raw_tid not in (None, "") and str(raw_tid).strip().isdigit():
                            tid_int = int(str(raw_tid).strip())
                            if tid_int > 0:
                                resolved_tmdb_id = tid_int
                except Exception as err:
                    logger.debug(
                        f"放送日历识别非 TMDB 订阅跳过：{src_key}/{media_id} {err}"
                    )
        raw_eps: Any = None
        if resolved_tmdb_id is not None:
            # 1) 优先兼容直接挂载 tmdb_episodes 的 MediaChain / 测试桩
            mc_ep_fn = getattr(media_chain, "tmdb_episodes", None)
            if callable(mc_ep_fn):
                try:
                    raw_eps = self._call_tmdb_episodes(
                        mc_ep_fn, resolved_tmdb_id, season, ep_group
                    )
                except Exception as err:
                    logger.debug(
                        f"放送日历 MediaChain.tmdb_episodes 失败：{resolved_tmdb_id} S{season} {err}"
                    )
            # 2) MoviePilot V3 正式宿主通过 TmdbChain.tmdb_episodes 提供单季分集（含 episode_group）
            if not raw_eps and tmdb_chain is not None:
                tc_ep_fn = getattr(tmdb_chain, "tmdb_episodes", None)
                if callable(tc_ep_fn):
                    try:
                        raw_eps = self._call_tmdb_episodes(
                            tc_ep_fn, resolved_tmdb_id, season, ep_group
                        )
                    except Exception as err:
                        logger.debug(
                            f"放送日历 TmdbChain.tmdb_episodes 失败：{resolved_tmdb_id} S{season} {err}"
                        )
            # 3) 回退 MediaChain.tmdb_info(season=...) 读取 episodes 字段
            if not raw_eps:
                mc_info_fn = getattr(media_chain, "tmdb_info", None)
                if callable(mc_info_fn):
                    try:
                        season_data = mc_info_fn(
                            tmdbid=resolved_tmdb_id, mtype=MediaType.TV, season=season
                        )
                        dumped = self._portal_dump(season_data)
                        if isinstance(dumped, dict) and isinstance(
                            dumped.get("episodes"), list
                        ):
                            raw_eps = dumped.get("episodes")
                    except Exception as err:
                        logger.debug(
                            f"放送日历 MediaChain.tmdb_info(season) 失败：{resolved_tmdb_id} S{season} {err}"
                        )
        normalized: List[Dict[str, Any]] = []
        for raw_ep in raw_eps or []:
            ep = self._portal_dump(raw_ep)
            if not isinstance(ep, dict):
                continue
            air_str = str(ep.get("air_date") or "").strip()[:10]
            if len(air_str) == 10 and air_str[4] == "-" and air_str[7] == "-":
                normalized.append(
                    {
                        "air_date": air_str,
                        "episode_number": ep.get("episode_number"),
                    }
                )
        with self._lock:
            self._portal_calendar_ep_cache[cache_key] = (now, normalized)
            if len(self._portal_calendar_ep_cache) > 512:
                self._portal_calendar_ep_cache.pop(
                    next(iter(self._portal_calendar_ep_cache))
                )
        return normalized

    def _fetch_calendar_movie_release_date(
        self,
        media_chain: Any,
        tmdb_chain: Any,
        tmdb_id: Optional[int],
        force: bool = False,
        media_source: Optional[MediaSource] = None,
        media_id: str = "",
    ) -> str:
        """拉取已订阅电影的数字发行日（缺失时回退上映日，YYYY-MM-DD），带内存缓存。"""
        if not hasattr(self, "_portal_calendar_movie_cache") or not isinstance(
            self._portal_calendar_movie_cache, dict
        ):
            self._portal_calendar_movie_cache = {}
        src_obj = media_source or (MediaSource.TMDB if tmdb_id else None)
        mid_str = str(media_id or (tmdb_id if tmdb_id else "")).strip()
        cache_key = (
            int(tmdb_id or 0),
            src_obj.value if src_obj is not None else "",
            mid_str,
        )
        now = time.time()
        if not force:
            with self._lock:
                cached = self._portal_calendar_movie_cache.get(cache_key)
                if cached:
                    ttl = 1800.0 if cached[1] else 120.0
                    if now - cached[0] <= ttl:
                        return cached[1]
        release_str = ""
        # 1) 优先与宿主 SubscribeCalendarChain 一致：recognize_media 读取最早数字发行日（type=4）或上映日
        rec_fn = getattr(media_chain, "recognize_media", None)
        if callable(rec_fn) and src_obj is not None and mid_str:
            try:
                media = rec_fn(
                    media_source=src_obj,
                    media_id=mid_str,
                    mtype=MediaType.MOVIE,
                )
                dumped = self._portal_dump(media)
                if isinstance(dumped, dict):
                    cand = self._earliest_digital_release_date(
                        dumped.get("release_dates")
                    ) or str(dumped.get("release_date") or "").strip()[:10]
                    if len(cand) == 10 and cand[4] == "-" and cand[7] == "-":
                        release_str = cand
            except Exception as err:
                logger.debug(
                    f"放送日历 recognize_media 读取电影发行日失败：{src_obj.value}/{mid_str} {err}"
                )
        # 2) 回退 tmdb_info 读取 release_date
        if not release_str and tmdb_id is not None and int(tmdb_id) > 0:
            for chain_obj in (media_chain, tmdb_chain):
                if chain_obj is None:
                    continue
                info_fn = getattr(chain_obj, "tmdb_info", None)
                if not callable(info_fn):
                    continue
                try:
                    info = info_fn(tmdbid=int(tmdb_id), mtype=MediaType.MOVIE)
                    dumped = self._portal_dump(info)
                    if isinstance(dumped, dict):
                        cand = self._earliest_digital_release_date(
                            dumped.get("release_dates")
                        ) or str(dumped.get("release_date") or "").strip()[:10]
                        if len(cand) == 10 and cand[4] == "-" and cand[7] == "-":
                            release_str = cand
                            break
                except Exception as err:
                    logger.debug(f"放送日历读取电影上映日失败：{tmdb_id} {err}")
        with self._lock:
            self._portal_calendar_movie_cache[cache_key] = (now, release_str)
            if len(self._portal_calendar_movie_cache) > 512:
                self._portal_calendar_movie_cache.pop(
                    next(iter(self._portal_calendar_movie_cache))
                )
        return release_str

    def _fetch_portal_calendar(
        self,
        year: Optional[int] = None,
        month: Optional[int] = None,
        force: bool = False,
    ) -> Dict[str, Any]:
        """聚合追更订阅分集精准播出日、已订电影上映日、全周每日放送与当月热门影视，生成整月与本周放送日历。"""
        today = date.today()
        target_year = year or today.year
        target_month = month or today.month
        today_wd = today.isoweekday()
        monday = today - timedelta(days=today_wd - 1)
        labels = ("周一", "周二", "周三", "周四", "周五", "周六", "周日")
        short_labels = ("一", "二", "三", "四", "五", "六", "日")

        first_wd_0based, days_in_month = calendar.monthrange(target_year, target_month)
        first_weekday = first_wd_0based + 1  # 1=周一 ... 7=周日
        month_prefix = f"{target_year:04d}-{target_month:02d}-"
        month_start = date(target_year, target_month, 1)
        month_end = date(target_year, target_month, days_in_month)

        month_buckets: Dict[int, List[Dict[str, Any]]] = {
            d: [] for d in range(1, days_in_month + 1)
        }
        month_seen: Dict[int, Set[Tuple[str, str]]] = {
            d: set() for d in range(1, days_in_month + 1)
        }
        week_buckets: Dict[int, List[Dict[str, Any]]] = {wd: [] for wd in range(1, 8)}
        week_seen: Dict[int, Set[Tuple[str, str]]] = {wd: set() for wd in range(1, 8)}

        def _item_key(item: Dict[str, Any]) -> Tuple[str, str]:
            if item.get("media_id"):
                return (str(item.get("media_source") or ""), str(item.get("media_id")))
            return (str(item.get("title") or ""), str(item.get("year") or ""))

        def _push_month_day(day_num: int, item: Dict[str, Any], limit: int = 30) -> bool:
            if day_num < 1 or day_num > days_in_month:
                return False
            if len(month_buckets[day_num]) >= limit:
                return False
            key = _item_key(item)
            if key in month_seen[day_num]:
                return False
            month_seen[day_num].add(key)
            month_buckets[day_num].append(dict(item))
            return True

        def _push_week_day(wd: int, item: Dict[str, Any], limit: int = 20) -> bool:
            if wd < 1 or wd > 7:
                return False
            if len(week_buckets[wd]) >= limit:
                return False
            key = _item_key(item)
            if key in week_seen[wd]:
                return False
            week_seen[wd].add(key)
            week_buckets[wd].append(dict(item))
            return True

        # 1) 优先从 MoviePilot 活跃订阅与近期完成订阅并发拉取分集精准播出日与电影上映日
        mp_sub_keys: Set[Tuple[str, str]] = set()
        mp_sub_titles: Set[str] = set()
        raw_subs_all: List[Any] = []
        try:
            raw_subs_all.extend(self._fetch_mp_subscriptions_all(max_items=200) or [])
        except Exception as err:
            logger.debug(f"放送日历读取活跃订阅跳过：{err}")
        try:
            raw_subs_all.extend(
                self._fetch_mp_subscription_history_all(max_items=60) or []
            )
        except Exception as err:
            logger.debug(f"放送日历读取订阅历史跳过：{err}")

        media_chain = MediaChain()
        tmdb_chain: Any = None
        try:
            from app.chain.tmdb import TmdbChain

            tmdb_chain = TmdbChain()
        except Exception as err:
            logger.debug(f"放送日历初始化 TmdbChain 跳过：{err}")

        tv_tasks: List[
            Tuple[Dict[str, Any], Optional[int], int, Optional[str], Optional[MediaSource], str]
        ] = []
        movie_tasks: List[
            Tuple[Dict[str, Any], Optional[int], str, Optional[MediaSource], str]
        ] = []
        seen_sub_tasks: Set[Tuple[str, str, int, str]] = set()
        for raw_sub in raw_subs_all:
            raw_data = self._portal_dump(raw_sub)
            if not isinstance(raw_data, dict):
                raw_data = {}
            sub = self._portal_subscription_payload(raw_sub)
            sub_mid = str(sub.get("media_id") or "").strip()
            sub_src = str(sub.get("media_source") or "").strip()
            parsed_src = self._media_source(
                sub.get("media_source") or raw_data.get("media_source")
            )
            sub_title = str(sub.get("name") or "").strip()
            sub_type = str(sub.get("type") or "").strip()
            episode_group = str(raw_data.get("episode_group") or "").strip() or None
            if sub_mid:
                mp_sub_keys.add((sub_src, sub_mid))
            if sub_title:
                mp_sub_titles.add(sub_title.lower())
            tmdb_id = self._extract_sub_tmdb_id(raw_data, sub)
            if (
                sub_type == "电视剧"
                and (tmdb_id is not None or (parsed_src is not None and bool(sub_mid)))
                and len(tv_tasks) < 120
            ):
                season_num = 1
                try:
                    if sub.get("season") not in (None, ""):
                        season_num = max(1, int(sub["season"]))
                except (TypeError, ValueError):
                    season_num = 1
                dedup_id = (
                    str(tmdb_id)
                    if tmdb_id is not None
                    else f"{parsed_src.value if parsed_src else sub_src}:{sub_mid}"
                )
                dedup_key = ("tv", dedup_id, season_num, episode_group or "")
                if dedup_key not in seen_sub_tasks:
                    seen_sub_tasks.add(dedup_key)
                    tv_tasks.append(
                        (sub, tmdb_id, season_num, episode_group, parsed_src, sub_mid)
                    )
            elif sub_type == "电影" and len(movie_tasks) < 60:
                dedup_id = (
                    str(tmdb_id)
                    if tmdb_id is not None
                    else (
                        f"{parsed_src.value if parsed_src else sub_src}:{sub_mid}"
                        if sub_mid
                        else sub_title
                    )
                )
                dedup_key = ("movie", dedup_id, 0, "")
                if dedup_key not in seen_sub_tasks:
                    seen_sub_tasks.add(dedup_key)
                    raw_rel = str(raw_data.get("release_date") or "").strip()[:10]
                    movie_tasks.append((sub, tmdb_id, raw_rel, parsed_src, sub_mid))

        tv_results: List[Tuple[Dict[str, Any], Optional[int], int, List[Dict[str, Any]]]] = []
        movie_results: List[Tuple[Dict[str, Any], Optional[int], str]] = []
        if tv_tasks or movie_tasks:
            worker_count = min(8, max(1, len(tv_tasks) + len(movie_tasks)))
            with ThreadPoolExecutor(max_workers=worker_count) as pool:
                tv_futs = [
                    (
                        sub,
                        tmdb_id,
                        season_num,
                        pool.submit(
                            self._fetch_calendar_sub_episodes,
                            media_chain,
                            tmdb_chain,
                            tmdb_id,
                            season_num,
                            force,
                            episode_group,
                            parsed_src,
                            sub_mid,
                        ),
                    )
                    for sub, tmdb_id, season_num, episode_group, parsed_src, sub_mid in tv_tasks
                ]
                movie_futs = []
                for sub, tmdb_id, raw_rel, parsed_src, sub_mid in movie_tasks:
                    if len(raw_rel) == 10 and raw_rel[4] == "-" and raw_rel[7] == "-":
                        movie_results.append((sub, tmdb_id, raw_rel))
                    elif tmdb_id is not None or (parsed_src is not None and bool(sub_mid)):
                        movie_futs.append(
                            (
                                sub,
                                tmdb_id,
                                pool.submit(
                                    self._fetch_calendar_movie_release_date,
                                    media_chain,
                                    tmdb_chain,
                                    tmdb_id,
                                    force,
                                    parsed_src,
                                    sub_mid,
                                ),
                            )
                        )
                for sub, tmdb_id, season_num, fut in tv_futs:
                    try:
                        episodes = fut.result() or []
                    except Exception as err:
                        logger.debug(
                            f"放送日历拉取分集跳过：{sub.get('name')} {err}"
                        )
                        episodes = []
                    tv_results.append((sub, tmdb_id, season_num, episodes))
                for sub, tmdb_id, fut in movie_futs:
                    try:
                        rel_str = fut.result() or ""
                    except Exception as err:
                        logger.debug(
                            f"放送日历拉取电影上映日跳过：{sub.get('name')} {err}"
                        )
                        rel_str = ""
                    if rel_str:
                        movie_results.append((sub, tmdb_id, rel_str))

        week_end = monday + timedelta(days=6)
        default_tmdb_src = MediaSource.TMDB.value
        for sub, tmdb_id, season_num, episodes in tv_results:
            sub_mid = str(sub.get("media_id") or (tmdb_id or "")).strip()
            sub_src = (
                str(sub.get("media_source") or default_tmdb_src).strip()
                or default_tmdb_src
            )
            sub_title = str(sub.get("name") or "").strip()
            day_eps: Dict[str, List[int]] = {}
            day_dates: Dict[str, date] = {}
            for ep in episodes:
                air_str = str(ep.get("air_date") or "").strip()[:10]
                if len(air_str) != 10 or air_str[4] != "-" or air_str[7] != "-":
                    continue
                try:
                    air_dt = datetime.strptime(air_str, "%Y-%m-%d").date()
                except ValueError:
                    continue
                if not air_str.startswith(month_prefix) and not (
                    monday <= air_dt <= week_end
                ):
                    continue
                day_dates[air_str] = air_dt
                bucket = day_eps.setdefault(air_str, [])
                ep_num_raw = ep.get("episode_number")
                try:
                    if ep_num_raw not in (None, ""):
                        bucket.append(int(ep_num_raw))
                except (TypeError, ValueError):
                    pass
            for air_str, ep_nums in day_eps.items():
                air_dt = day_dates[air_str]
                ep_label = self._format_episode_range(season_num, ep_nums)
                sub_item = {
                    "title": sub_title,
                    "year": sub.get("year") or "",
                    "type": "电视剧",
                    "media_source": sub_src,
                    "media_id": sub_mid,
                    "number_of_seasons": season_num,
                    "season": season_num,
                    "poster": sub.get("poster"),
                    "backdrop": sub.get("backdrop"),
                    "overview": sub.get("description") or "",
                    "vote": sub.get("vote"),
                    "release_date": air_str,
                    "episode_label": ep_label,
                    "subscribed": True,
                    "my_subscribed": False,
                }
                if air_str.startswith(month_prefix):
                    _push_month_day(air_dt.day, sub_item, limit=30)
                if monday <= air_dt <= week_end:
                    _push_week_day(air_dt.isoweekday(), sub_item, limit=20)

        for sub, tmdb_id, rel_str in movie_results:
            if len(rel_str) != 10 or rel_str[4] != "-" or rel_str[7] != "-":
                continue
            try:
                rel_dt = datetime.strptime(rel_str, "%Y-%m-%d").date()
            except ValueError:
                continue
            in_month = rel_str.startswith(month_prefix)
            in_week = monday <= rel_dt <= week_end
            if not in_month and not in_week:
                continue
            sub_mid = str(sub.get("media_id") or (tmdb_id or "")).strip()
            sub_src = (
                str(sub.get("media_source") or default_tmdb_src).strip()
                or default_tmdb_src
            )
            movie_item = {
                "title": str(sub.get("name") or "").strip(),
                "year": sub.get("year") or rel_str[:4],
                "type": "电影",
                "media_source": sub_src,
                "media_id": sub_mid,
                "poster": sub.get("poster"),
                "backdrop": sub.get("backdrop"),
                "overview": sub.get("description") or "",
                "vote": sub.get("vote"),
                "release_date": rel_str,
                "episode_label": "",
                "subscribed": True,
                "my_subscribed": False,
            }
            if in_month:
                _push_month_day(rel_dt.day, movie_item, limit=30)
            if in_week:
                _push_week_day(rel_dt.isoweekday(), movie_item, limit=20)

        def _is_mp_subscribed(cand: Dict[str, Any]) -> bool:
            key = (str(cand.get("media_source") or ""), str(cand.get("media_id") or ""))
            if key[1] and key in mp_sub_keys:
                return True
            t = str(cand.get("title") or "").strip().lower()
            return bool(t and t in mp_sub_titles)

        def _candidate_year(cand: Dict[str, Any], exact_dt: Optional[date]) -> Optional[int]:
            if exact_dt is not None:
                return exact_dt.year
            y_str = str(cand.get("year") or "").strip()[:4]
            if y_str.isdigit():
                return int(y_str)
            return None

        # 2) 拉取全周每日放送（分页拉满 Bangumi 周一~周日）与当月/当季热门影视（严格过滤历年老片老剧）
        chain = RecommendChain()
        weekly_shows: List[Tuple[int, Dict[str, Any], Optional[date], bool]] = []
        seen_global: Set[Tuple[str, str]] = set()
        min_recent_year = target_year - 1
        is_current_or_near_month = (
            abs((target_year - today.year) * 12 + (target_month - today.month)) <= 1
        )

        # (method_name, default_type, trust_wd, max_pages, page_size)
        source_plan = (
            ("bangumi_calendar", MediaType.TV, True, 6, 50),
            ("tmdb_tvs", MediaType.TV, False, 2, 0),
            ("tmdb_movies", MediaType.MOVIE, False, 2, 0),
            ("douban_movie_showing", MediaType.MOVIE, False, 1, 0),
            ("douban_tv_hot", MediaType.TV, False, 1, 0),
            ("douban_tvs", MediaType.TV, False, 1, 0),
        )
        for method_name, default_type, trust_wd, max_pages, page_size in source_plan:
            func = getattr(chain, method_name, None)
            if not callable(func):
                continue
            prev_page_sig: Optional[Tuple[str, ...]] = None
            for page_num in range(1, max_pages + 1):
                used_paging = True
                try:
                    if page_size > 0:
                        raw_list = func(page=page_num, count=page_size)
                    else:
                        raw_list = func(page=page_num)
                except TypeError:
                    try:
                        raw_list = func(page=page_num)
                    except TypeError:
                        if page_num > 1:
                            break
                        used_paging = False
                        try:
                            raw_list = func()
                        except Exception as err:
                            logger.warning(f"门户拉取放送日历失败：{method_name} {err}")
                            raw_list = []
                    except Exception as err:
                        logger.warning(f"门户拉取放送日历失败：{method_name} {err}")
                        raw_list = []
                except Exception as err:
                    logger.warning(f"门户拉取放送日历失败：{method_name} {err}")
                    raw_list = []
                if not raw_list:
                    break
                cur_sig = tuple(
                    str(
                        self._portal_dump(it).get("title")
                        or self._portal_dump(it).get("name")
                        or ""
                    )
                    for it in raw_list[:5]
                )
                if prev_page_sig is not None and cur_sig == prev_page_sig:
                    break
                prev_page_sig = cur_sig
                for raw in raw_list:
                    data = self._portal_dump(raw)
                    candidate = self._portal_trending_candidate(raw, default_type)
                    if candidate is None:
                        continue
                    candidate["episode_label"] = ""
                    is_sub = _is_mp_subscribed(candidate)
                    candidate["subscribed"] = is_sub
                    candidate["my_subscribed"] = False
                    gkey = _item_key(candidate)
                    if gkey in seen_global:
                        continue
                    seen_global.add(gkey)
                    exact_dt = (
                        self._parse_air_date(data) if isinstance(data, dict) else None
                    )
                    wd = (
                        self._parse_air_weekday(data)
                        if isinstance(data, dict)
                        else None
                    )
                    cand_year = _candidate_year(candidate, exact_dt)

                    # 过滤早于目标年前一年的老作品（如 1971 假面骑士、1993 忍者乱太郎、2005 无限挑战）
                    if (
                        not is_sub
                        and cand_year is not None
                        and cand_year < min_recent_year
                    ):
                        continue

                    # 精确落在目标月份内的电影/首播剧集直接放到对应日期格
                    if exact_dt is not None and month_start <= exact_dt <= month_end:
                        _push_month_day(exact_dt.day, candidate, limit=28)
                        if monday <= exact_dt <= week_end:
                            _push_week_day(exact_dt.isoweekday(), candidate, limit=20)

                    # 仅将当季 Bangumi 番表或近 90 天内开播的新剧按星期映射到当月放送日
                    if trust_wd:
                        if wd is not None:
                            weekly_shows.append((wd, candidate, exact_dt, True))
                    elif (
                        wd is not None
                        and candidate.get("type") == "电视剧"
                        and exact_dt is not None
                        and 0 <= (month_end - exact_dt).days <= 90
                    ):
                        weekly_shows.append((wd, candidate, exact_dt, False))
                if not used_paging:
                    break
                if page_size > 0 and len(raw_list) < page_size:
                    break

        # 将当季周更番剧/新剧按星期映射到目标月份对应日期（尊重开播日且不跨远期月份）
        for wd, cand, exact_dt, trust_wd in weekly_shows:
            week_day_dt = monday + timedelta(days=wd - 1)
            if trust_wd:
                if exact_dt is None or week_day_dt >= exact_dt:
                    _push_week_day(wd, cand, limit=20)
            elif exact_dt is not None and 0 <= (week_day_dt - exact_dt).days <= 90:
                _push_week_day(wd, cand, limit=16)

            if not is_current_or_near_month:
                continue
            for day_num in range(1, days_in_month + 1):
                day_dt = date(target_year, target_month, day_num)
                if day_dt.isoweekday() != wd:
                    continue
                if exact_dt is not None and day_dt < exact_dt:
                    continue
                if not trust_wd and exact_dt is not None and (day_dt - exact_dt).days > 90:
                    continue
                _push_month_day(day_num, cand, limit=24 if trust_wd else 16)

        all_cal_items: List[Dict[str, Any]] = []
        for bucket in week_buckets.values():
            all_cal_items.extend(bucket)
        for bucket in month_buckets.values():
            all_cal_items.extend(bucket)
        self._localize_portal_candidates_zh(all_cal_items, max_fetch=8)

        week_days = []
        for wd in range(1, 8):
            day_date = monday + timedelta(days=wd - 1)
            week_days.append(
                {
                    "weekday": wd,
                    "label": labels[wd - 1],
                    "short_label": short_labels[wd - 1],
                    "date": day_date.strftime("%Y-%m-%d"),
                    "short_date": day_date.strftime("%m-%d"),
                    "day_num": day_date.day,
                    "is_today": day_date == today,
                    "items": week_buckets[wd],
                }
            )

        month_days = []
        for day_num in range(1, days_in_month + 1):
            day_date = date(target_year, target_month, day_num)
            wd = day_date.isoweekday()
            month_days.append(
                {
                    "weekday": wd,
                    "label": labels[wd - 1],
                    "short_label": short_labels[wd - 1],
                    "date": day_date.strftime("%Y-%m-%d"),
                    "short_date": day_date.strftime("%m-%d"),
                    "day_num": day_num,
                    "is_today": day_date == today,
                    "items": month_buckets[day_num],
                }
            )

        return {
            "today_weekday": today_wd,
            "today_date": today.strftime("%Y-%m-%d"),
            "month": f"{target_year:04d}-{target_month:02d}",
            "month_label": f"{target_year}年{target_month}月",
            "year": target_year,
            "month_num": target_month,
            "first_weekday": first_weekday,
            "days_in_month": days_in_month,
            "days": week_days,
            "month_days": month_days,
        }

    async def api_portal_media_calendar(self, request: Request) -> Response:
        """返回门户首页整月与本周放送日历（支持 ?month=YYYY-MM）。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        openid = str((session or {}).get("openid") or "").strip()
        today = date.today()
        year, month = self._parse_calendar_month(
            request.query_params.get("month"), today
        )
        cache_key = f"{year:04d}-{month:02d}"
        force = str(request.query_params.get("refresh") or "").strip() in {
            "1",
            "true",
            "yes",
        }
        now = time.time()
        if not hasattr(self, "_portal_calendar_cache") or not isinstance(
            self._portal_calendar_cache, dict
        ):
            self._portal_calendar_cache = {}
        if not force:
            with self._lock:
                cached = self._portal_calendar_cache.get(cache_key)
                if cached and now - cached[0] <= self.PORTAL_CALENDAR_CACHE_TTL:
                    return self._portal_ok(
                        self._annotate_calendar_user_subs(cached[1], openid)
                    )
        payload = await asyncio.to_thread(
            self._fetch_portal_calendar, year, month, force
        )
        if any(day.get("items") for day in payload.get("month_days", [])) or any(
            day.get("items") for day in payload.get("days", [])
        ):
            with self._lock:
                self._portal_calendar_cache[cache_key] = (time.time(), payload)
        return self._portal_ok(self._annotate_calendar_user_subs(payload, openid))

    def _portal_tmdb_image(self, raw: Any, size: str = "w500") -> Optional[str]:
        """将完整或相对 TMDB 图片路径转换为门户代理地址。"""
        if raw is None:
            return None
        text = str(raw).strip()
        if not text:
            return None
        text = self._unwrap_portal_image_source(text)
        if text.startswith("/") and not text.startswith("/api/"):
            text = f"https://image.tmdb.org/t/p/{size}{text}"
        if "/original/" in text and size:
            text = text.replace("/original/", f"/{size}/")
        return self._portal_image_url(text)

    def _portal_serialize_episodes(self, raw_episodes: Any) -> List[Dict[str, Any]]:
        """将分集列表规整为门户可展示结构。"""
        items: List[Dict[str, Any]] = []
        if not isinstance(raw_episodes, list):
            return items
        for ep in raw_episodes:
            ep_dict = self._portal_dump(ep)
            if not isinstance(ep_dict, dict):
                continue
            ep_num = ep_dict.get("episode_number")
            try:
                ep_num_int = int(ep_num)
            except (TypeError, ValueError):
                continue
            if ep_num_int <= 0:
                continue
            try:
                ep_runtime = int(ep_dict.get("runtime") or 0) or None
            except (TypeError, ValueError):
                ep_runtime = None
            try:
                ep_vote_raw = ep_dict.get("vote_average")
                ep_vote = float(ep_vote_raw) if ep_vote_raw not in (None, "") else None
            except (TypeError, ValueError):
                ep_vote = None
            still_raw = ep_dict.get("still_path") or ep_dict.get("still")
            items.append(
                {
                    "episode_number": ep_num_int,
                    "name": str(ep_dict.get("name") or f"第 {ep_num_int} 集").strip(),
                    "still": self._portal_tmdb_image(still_raw, "w500"),
                    "air_date": str(ep_dict.get("air_date") or "").strip(),
                    "runtime": ep_runtime,
                    "overview": str(ep_dict.get("overview") or "").strip(),
                    "vote": ep_vote,
                }
            )
        items.sort(key=lambda item: item["episode_number"])
        return items[:120]

    def _portal_detail_payload(
        self,
        media: Any,
        fallback_title: str,
        fallback_year: str,
        fallback_type: Optional[MediaType],
        fallback_source: Optional[MediaSource],
        fallback_id: str,
        selected_season: Optional[int] = None,
        episodes: Optional[List[Dict[str, Any]]] = None,
    ) -> Dict[str, Any]:
        """将宿主 MediaInfo 规整为门户影视详情结构。"""
        data = self._portal_dump(media)
        if not isinstance(data, dict):
            data = {}
        title = str(data.get("title") or fallback_title or "").strip()
        original_title = str(
            data.get("original_title") or data.get("en_title") or ""
        ).strip()
        if original_title == title:
            original_title = ""
        mtype = (
            self._media_type(data.get("type") or data.get("media_type"))
            or fallback_type
            or MediaType.UNKNOWN
        )
        source = (
            self._media_source(data.get("media_source") or data.get("source"))
            or fallback_source
        )
        media_id = str(
            data.get("media_id")
            or data.get("tmdb_id")
            or data.get("douban_id")
            or fallback_id
            or ""
        ).strip()
        year = str(data.get("year") or fallback_year or "").strip()
        release_date = str(
            data.get("release_date") or data.get("first_air_date") or ""
        ).strip()
        if not year and len(release_date) >= 4 and release_date[:4].isdigit():
            year = release_date[:4]
        poster = data.get("poster_path") or data.get("poster")
        backdrop = data.get("backdrop_path") or data.get("backdrop")
        try:
            vote_raw = data.get("vote_average")
            if vote_raw is None:
                vote_raw = data.get("vote")
            vote = float(vote_raw) if vote_raw not in (None, "") else None
        except (TypeError, ValueError):
            vote = None
        try:
            vote_count = int(data.get("vote_count") or 0) or None
        except (TypeError, ValueError):
            vote_count = None
        try:
            runtime = int(data.get("runtime") or 0) or None
        except (TypeError, ValueError):
            runtime = None
        if runtime is None and isinstance(data.get("episode_run_time"), list):
            for rt in data.get("episode_run_time") or []:
                try:
                    rt_int = int(rt)
                except (TypeError, ValueError):
                    continue
                if rt_int > 0:
                    runtime = rt_int
                    break

        genres: List[str] = []
        for g in data.get("genres") or []:
            if isinstance(g, dict):
                name = str(g.get("name") or "").strip()
            else:
                name = str(g or "").strip()
            if name and name not in genres:
                genres.append(name)
            if len(genres) >= 6:
                break

        countries: List[str] = []
        for c in data.get("production_countries") or data.get("origin_country") or []:
            if isinstance(c, dict):
                name = str(c.get("name") or c.get("iso_3166_1") or "").strip()
            else:
                name = str(c or "").strip()
            if name and name not in countries:
                countries.append(name)
            if len(countries) >= 4:
                break

        studios: List[str] = []
        for raw_studio in list(data.get("production_companies") or []) + list(
            data.get("networks") or []
        ):
            if isinstance(raw_studio, dict):
                name = str(raw_studio.get("name") or "").strip()
            else:
                name = str(raw_studio or "").strip()
            if name and name not in studios:
                studios.append(name)
            if len(studios) >= 4:
                break

        spoken_languages: List[str] = []
        for lang in data.get("spoken_languages") or []:
            if isinstance(lang, dict):
                name = str(
                    lang.get("name")
                    or lang.get("english_name")
                    or lang.get("iso_639_1")
                    or ""
                ).strip()
            else:
                name = str(lang or "").strip()
            if name and name not in spoken_languages:
                spoken_languages.append(name)
            if len(spoken_languages) >= 4:
                break
        original_language = str(data.get("original_language") or "").strip()
        if not spoken_languages and original_language:
            spoken_languages.append(original_language)

        raw_tmdb_info = data.get("tmdb_info") if isinstance(data.get("tmdb_info"), dict) else None
        crew, directors = self._portal_extract_crew(data, tmdb_info=raw_tmdb_info)

        credits: List[Dict[str, Any]] = []
        seen_credits: Set[str] = set()
        actors: List[str] = []
        for a in data.get("actors") or []:
            person = self._portal_serialize_person(a, default_kind="actor", default_role="演员")
            if not person:
                continue
            name = person["name"]
            if name not in actors and len(actors) < 16:
                actors.append(name)
            if name not in seen_credits and len(credits) < 20:
                seen_credits.add(name)
                credits.append(person)

        seasons_list: List[Dict[str, Any]] = []
        raw_season_info = data.get("season_info") or []
        if isinstance(raw_season_info, list):
            for s_item in raw_season_info:
                s_dict = self._portal_dump(s_item)
                if not isinstance(s_dict, dict):
                    continue
                s_num = s_dict.get("season_number")
                try:
                    s_num_int = int(s_num)
                except (TypeError, ValueError):
                    continue
                if s_num_int <= 0:
                    continue
                seasons_list.append(
                    {
                        "season_number": s_num_int,
                        "name": str(s_dict.get("name") or f"第 {s_num_int} 季").strip(),
                        "episode_count": s_dict.get("episode_count"),
                        "air_date": str(s_dict.get("air_date") or "").strip(),
                        "overview": str(s_dict.get("overview") or "").strip(),
                        "poster": self._portal_tmdb_image(
                            s_dict.get("poster_path") or s_dict.get("poster"), "w300"
                        ),
                    }
                )
        number_of_seasons = data.get("number_of_seasons")
        try:
            number_of_seasons = int(number_of_seasons) if number_of_seasons else None
        except (TypeError, ValueError):
            number_of_seasons = None
        if not number_of_seasons and seasons_list:
            number_of_seasons = len(seasons_list)
        try:
            number_of_episodes = int(data.get("number_of_episodes") or 0) or None
        except (TypeError, ValueError):
            number_of_episodes = None

        tmdb_id: Optional[int] = None
        raw_tmdb_id = data.get("tmdb_id") or (
            media_id if source == MediaSource.TMDB else None
        )
        try:
            tmdb_id = int(raw_tmdb_id) if raw_tmdb_id not in (None, "") else None
        except (TypeError, ValueError):
            tmdb_id = None
        imdb_id = str(data.get("imdb_id") or "").strip()
        douban_id = str(
            data.get("douban_id")
            or (media_id if source == MediaSource.Douban else "")
            or ""
        ).strip()

        return {
            "title": title,
            "original_title": original_title,
            "year": year,
            "type": mtype.value if mtype is not None else "未知",
            "media_source": source.value if source is not None else "",
            "media_id": media_id,
            "tmdb_id": tmdb_id,
            "imdb_id": imdb_id,
            "douban_id": douban_id,
            "poster": self._portal_tmdb_image(poster, "w500"),
            "backdrop": self._portal_tmdb_image(backdrop, "w1280"),
            "vote": vote,
            "vote_count": vote_count,
            "overview": str(data.get("overview") or "").strip(),
            "release_date": release_date,
            "runtime": runtime,
            "status": str(data.get("status") or "").strip(),
            "tagline": str(data.get("tagline") or "").strip(),
            "original_language": original_language,
            "languages": spoken_languages,
            "studios": studios,
            "genres": genres,
            "countries": countries,
            "actors": actors,
            "directors": directors,
            "crew": crew,
            "credits": credits,
            "in_library": False,
            "subscribed": False,
            "number_of_seasons": number_of_seasons,
            "number_of_episodes": number_of_episodes,
            "selected_season": selected_season,
            "seasons": seasons_list[:20],
            "episodes": episodes or [],
        }

    @staticmethod
    def _portal_localize_crew_role(raw_role: str) -> str:
        """将常见 TMDB 英文主创职位转换为简洁中文标签。"""
        role = str(raw_role or "").strip()
        if not role:
            return "主创"
        mapping = {
            "director": "导演",
            "series director": "总导演",
            "co-director": "联合导演",
            "assistant director": "副导演",
            "creator": "主创",
            "original series creator": "主创",
            "showrunner": "剧集统筹",
            "executive producer": "监制",
            "producer": "制片人",
            "co-producer": "联合制片",
            "writer": "编剧",
            "screenplay": "编剧",
            "teleplay": "编剧",
            "story": "故事",
            "series composition": "系列构成",
            "novel": "原作",
            "original story": "原作",
            "comic book": "原作",
            "manga": "原作",
            "editor": "剪辑",
            "director of photography": "摄影",
            "original music composer": "配乐",
            "music": "配乐",
            "composer": "配乐",
            "character designer": "角色设计",
            "character design": "角色设计",
            "animation director": "作画监督",
            "art direction": "美术",
            "production design": "美术设计",
        }
        return mapping.get(role.lower(), role)

    def _portal_extract_crew(
        self,
        data: Dict[str, Any],
        tmdb_info: Optional[Dict[str, Any]] = None,
    ) -> Tuple[List[Dict[str, Any]], List[str]]:
        """聚合 MediaInfo.directors、剧集 created_by 与 TMDB credits.crew，输出去重主创团队。"""
        crew: List[Dict[str, Any]] = []
        seen_crew: Set[Tuple[str, str]] = set()
        directors: List[str] = []

        def _append_person(raw: Any, default_role: str) -> None:
            person = self._portal_serialize_person(
                raw, default_kind="director", default_role=default_role
            )
            if not person:
                return
            name = person["name"]
            role = self._portal_localize_crew_role(person["role"])
            person["role"] = role
            person["kind"] = "director"
            if name not in directors and len(directors) < 8:
                directors.append(name)
            key = (name, role)
            if key not in seen_crew and len(crew) < 12:
                seen_crew.add(key)
                crew.append(person)

        for d in data.get("directors") or []:
            _append_person(d, "导演")

        for c in data.get("created_by") or []:
            _append_person(c, "主创")

        info_dict = tmdb_info if isinstance(tmdb_info, dict) else {}
        for c in info_dict.get("created_by") or []:
            _append_person(c, "主创")

        raw_crew_pool: List[Any] = []
        if isinstance(data.get("crew"), list):
            raw_crew_pool.extend(data.get("crew") or [])
        credits_block = info_dict.get("credits")
        if isinstance(credits_block, dict) and isinstance(credits_block.get("crew"), list):
            raw_crew_pool.extend(credits_block.get("crew") or [])

        if raw_crew_pool:
            priority_jobs = {
                "director": 0,
                "series director": 1,
                "creator": 2,
                "original series creator": 2,
                "showrunner": 3,
                "series composition": 4,
                "writer": 5,
                "screenplay": 5,
                "teleplay": 5,
                "story": 6,
                "novel": 7,
                "original story": 7,
                "comic book": 7,
                "manga": 7,
                "executive producer": 8,
                "producer": 9,
                "original music composer": 10,
                "music": 10,
                "character designer": 11,
                "character design": 11,
                "animation director": 12,
                "director of photography": 13,
                "editor": 14,
            }
            ranked: List[Tuple[int, int, Any]] = []
            fallback: List[Any] = []
            for idx, entry in enumerate(raw_crew_pool):
                dumped = self._portal_dump(entry)
                if not isinstance(dumped, dict):
                    fallback.append(entry)
                    continue
                job = str(dumped.get("job") or dumped.get("role") or "").strip().lower()
                if job in priority_jobs:
                    ranked.append((priority_jobs[job], idx, dumped))
                else:
                    fallback.append(dumped)
            ranked.sort(key=lambda item: (item[0], item[1]))
            for _prio, _idx, entry in ranked:
                _append_person(entry, "主创")
                if len(crew) >= 12:
                    break
            if not crew:
                for entry in fallback[:8]:
                    _append_person(entry, "主创")
                    if len(crew) >= 8:
                        break

        return crew, directors

    def _portal_extract_person_avatar(self, item: Dict[str, Any]) -> Optional[str]:
        """从 MoviePilot MediaPerson / TMDB / 豆瓣演职员结构中提取头像链接。"""
        raw = item.get("profile_path") or item.get("avatar") or item.get("images")
        if isinstance(raw, dict):
            raw = raw.get("large") or raw.get("normal") or raw.get("medium") or raw.get("small")
        if not raw and isinstance(item.get("images"), dict):
            imgs = item["images"]
            raw = imgs.get("large") or imgs.get("normal") or imgs.get("medium")
        return self._portal_tmdb_image(raw, "w185")

    def _portal_serialize_person(
        self,
        raw: Any,
        *,
        default_kind: str = "actor",
        default_role: str = "演员",
    ) -> Optional[Dict[str, Any]]:
        """统一归一化 MoviePilot MediaPerson / dict / 字符串演职员条目。"""
        if isinstance(raw, str):
            name = raw.strip()
            if not name:
                return None
            return {
                "name": name,
                "role": default_role,
                "kind": default_kind,
                "avatar": None,
            }
        item = self._portal_dump(raw)
        if not isinstance(item, dict):
            return None
        name = str(item.get("name") or item.get("original_name") or "").strip()
        if not name:
            return None
        role = str(
            item.get("character") or item.get("job") or item.get("role") or ""
        ).strip()
        if not role and isinstance(item.get("roles"), list):
            for role_item in item.get("roles") or []:
                role_dict = self._portal_dump(role_item)
                if isinstance(role_dict, dict):
                    cand = str(
                        role_dict.get("character") or role_dict.get("job") or ""
                    ).strip()
                    if cand:
                        role = cand
                        break
        if not role and isinstance(item.get("jobs"), list):
            for job_item in item.get("jobs") or []:
                job_dict = self._portal_dump(job_item)
                if isinstance(job_dict, dict):
                    cand = str(job_dict.get("job") or "").strip()
                    if cand:
                        role = cand
                        break
        if not role:
            role = default_role
        kind = "director" if (default_kind == "director" or item.get("job")) else "actor"
        avatar = self._portal_extract_person_avatar(item)
        return {
            "name": name,
            "role": role,
            "kind": kind,
            "avatar": avatar,
        }

    def _fetch_portal_credits(
        self,
        tmdb_id: Optional[int],
        mtype: Optional[MediaType],
    ) -> List[Dict[str, Any]]:
        """调用宿主 TmdbChain 拉取完整演员阵容（含头像与饰演角色），与 MoviePilot 详情页保持一致。"""
        if not tmdb_id:
            return []
        try:
            from app.chain.tmdb import TmdbChain

            tmdb_chain = TmdbChain()
            if mtype == MediaType.TV:
                raw_persons = tmdb_chain.tv_credits(tmdbid=tmdb_id, page=1)
            else:
                raw_persons = tmdb_chain.movie_credits(tmdbid=tmdb_id, page=1)
        except Exception as err:
            logger.debug(f"门户通过 TmdbChain 读取演职员失败：{tmdb_id} {err}")
            return []
        result: List[Dict[str, Any]] = []
        seen: Set[str] = set()
        for raw_person in raw_persons or []:
            person = self._portal_serialize_person(
                raw_person, default_kind="actor", default_role="演员"
            )
            if not person or person["name"] in seen:
                continue
            seen.add(person["name"])
            result.append(person)
            if len(result) >= 20:
                break
        return result

    def _fetch_portal_season_episodes(
        self,
        chain: Any,
        tmdb_id: Optional[int],
        season: Optional[int],
    ) -> List[Dict[str, Any]]:
        """尽量从宿主 TMDB 能力读取单季分集列表与剧照，失败时安全降级为空。"""
        if not tmdb_id or not season or season <= 0:
            return []
        try:
            tmdb_info_fn = getattr(chain, "tmdb_info", None)
            if callable(tmdb_info_fn):
                season_data = tmdb_info_fn(
                    tmdbid=tmdb_id, mtype=MediaType.TV, season=season
                )
                dumped = self._portal_dump(season_data)
                if isinstance(dumped, dict) and isinstance(dumped.get("episodes"), list):
                    return self._portal_serialize_episodes(dumped.get("episodes"))
        except Exception as err:
            logger.debug(f"门户读取 TMDB 季分集失败：{tmdb_id} S{season} {err}")
        try:
            from app.chain.tmdb import TmdbChain

            tmdb_chain = TmdbChain()
            ep_fn = getattr(tmdb_chain, "tmdb_episodes", None)
            if callable(ep_fn):
                raw_eps = ep_fn(tmdbid=tmdb_id, season=season)
                return self._portal_serialize_episodes(raw_eps)
        except Exception as err:
            logger.debug(f"门户通过 TmdbChain 读取分集失败：{tmdb_id} S{season} {err}")
        return []

    def _fetch_portal_media_detail(
        self,
        title: str,
        year: str,
        mtype: Optional[MediaType],
        source: Optional[MediaSource],
        media_id: str,
        season: Optional[int] = None,
    ) -> Dict[str, Any]:
        """调用宿主 MediaChain 补全影视详情（简介、演职员、出品方、分季与分集等）。"""
        chain = MediaChain()
        media = None
        meta = MetaInfo(title=title) if title else None
        if meta is not None and year:
            meta.year = year
        if meta is not None and mtype is not None and mtype != MediaType.UNKNOWN:
            meta.type = mtype
        # MoviePilot V3 契约：MediaChain.recognize_media 接收 media_source / media_id（见 app/chain/_recognition.py）
        kwargs: Dict[str, Any] = {}
        if mtype is not None and mtype != MediaType.UNKNOWN:
            kwargs["mtype"] = mtype
        if source is not None and media_id:
            kwargs["media_source"] = source
            kwargs["media_id"] = media_id
        elif meta is not None:
            kwargs["meta"] = meta
        try:
            media = chain.recognize_media(**kwargs)
            if media is None and meta is not None and "meta" not in kwargs:
                meta_kwargs: Dict[str, Any] = {"meta": meta}
                if mtype is not None and mtype != MediaType.UNKNOWN:
                    meta_kwargs["mtype"] = mtype
                media = chain.recognize_media(**meta_kwargs)
        except TypeError:
            # 兼容旧版宿主（V2 风格 tmdbid / doubanid 关键字参数）
            legacy_kwargs: Dict[str, Any] = {}
            if meta is not None:
                legacy_kwargs["meta"] = meta
            if mtype is not None and mtype != MediaType.UNKNOWN:
                legacy_kwargs["mtype"] = mtype
            if source == MediaSource.TMDB and media_id.isdigit():
                legacy_kwargs["tmdbid"] = int(media_id)
            elif source == MediaSource.Douban and media_id:
                legacy_kwargs["doubanid"] = media_id
            try:
                media = chain.recognize_media(**legacy_kwargs)
            except Exception as err:
                logger.warning(f"门户读取影视详情失败：{title} {err}")
                media = None
        except Exception as err:
            logger.warning(f"门户读取影视详情失败：{title} {err}")
            media = None

        if media is not None:
            obtain_images = getattr(chain, "obtain_images", None)
            if callable(obtain_images):
                try:
                    obtain_images(media)
                except Exception as err:
                    logger.debug(f"门户补全影视图片失败：{title} {err}")

        payload = self._portal_detail_payload(
            media,
            fallback_title=title,
            fallback_year=year,
            fallback_type=mtype,
            fallback_source=source,
            fallback_id=media_id,
            selected_season=season,
        )
        resolved_type = self._media_type(payload.get("type")) or mtype
        is_tv = payload.get("type") == MediaType.TV.value
        target_season = season
        if is_tv and not target_season:
            seasons = payload.get("seasons") or []
            if seasons:
                target_season = int(seasons[0]["season_number"])
            else:
                target_season = 1
        if is_tv and target_season:
            payload["selected_season"] = target_season
            eps = self._fetch_portal_season_episodes(
                chain, payload.get("tmdb_id"), target_season
            )
            if eps:
                payload["episodes"] = eps

        # 宿主识别命中缓存时 MediaInfo.clear() 会清空 directors / tmdb_info / studios 等，
        # 且剧集主创通常位于 created_by / credits.crew，需要按需用 MediaChain.tmdb_info 补齐。
        raw_tmdb_info = getattr(media, "tmdb_info", None)
        if not isinstance(raw_tmdb_info, dict):
            raw_tmdb_info = {}
        tmdb_id = payload.get("tmdb_id")
        need_tmdb_hydrate = bool(
            tmdb_id
            and (
                not payload.get("crew")
                or not payload.get("studios")
                or not payload.get("genres")
                or not payload.get("release_date")
                or (is_tv and not payload.get("seasons"))
            )
        )
        if need_tmdb_hydrate:
            tmdb_info_fn = getattr(chain, "tmdb_info", None)
            if callable(tmdb_info_fn):
                try:
                    fetched_info = tmdb_info_fn(tmdbid=tmdb_id, mtype=resolved_type)
                    dumped_info = self._portal_dump(fetched_info)
                    if isinstance(dumped_info, dict) and dumped_info:
                        raw_tmdb_info = dumped_info
                except Exception as err:
                    logger.debug(f"门户补齐 TMDB 详情与主创失败：{tmdb_id} {err}")

        if raw_tmdb_info:
            if not payload.get("original_title"):
                raw_orig = str(
                    raw_tmdb_info.get("original_title")
                    or raw_tmdb_info.get("original_name")
                    or ""
                ).strip()
                if raw_orig and raw_orig != payload.get("title"):
                    payload["original_title"] = raw_orig
            if not payload.get("overview") and raw_tmdb_info.get("overview"):
                payload["overview"] = str(raw_tmdb_info.get("overview") or "").strip()
            if not payload.get("release_date"):
                raw_date = str(
                    raw_tmdb_info.get("release_date")
                    or raw_tmdb_info.get("first_air_date")
                    or ""
                ).strip()
                if raw_date:
                    payload["release_date"] = raw_date
                    if not payload.get("year") and len(raw_date) >= 4 and raw_date[:4].isdigit():
                        payload["year"] = raw_date[:4]
            if not payload.get("runtime"):
                raw_rt = raw_tmdb_info.get("runtime")
                if not raw_rt and isinstance(raw_tmdb_info.get("episode_run_time"), list):
                    for cand_rt in raw_tmdb_info.get("episode_run_time") or []:
                        if cand_rt:
                            raw_rt = cand_rt
                            break
                try:
                    rt_int = int(raw_rt or 0)
                    if rt_int > 0:
                        payload["runtime"] = rt_int
                except (TypeError, ValueError):
                    pass
            if payload.get("vote") is None and raw_tmdb_info.get("vote_average") not in (None, ""):
                try:
                    payload["vote"] = float(raw_tmdb_info["vote_average"])
                except (TypeError, ValueError):
                    pass
            if not payload.get("vote_count") and raw_tmdb_info.get("vote_count"):
                try:
                    vc = int(raw_tmdb_info["vote_count"])
                    if vc > 0:
                        payload["vote_count"] = vc
                except (TypeError, ValueError):
                    pass
            if not payload.get("poster") and raw_tmdb_info.get("poster_path"):
                payload["poster"] = self._portal_tmdb_image(raw_tmdb_info.get("poster_path"), "w500")
            if not payload.get("backdrop") and raw_tmdb_info.get("backdrop_path"):
                payload["backdrop"] = self._portal_tmdb_image(raw_tmdb_info.get("backdrop_path"), "w1280")
            if not payload.get("crew"):
                hydrated_crew, hydrated_directors = self._portal_extract_crew(
                    {}, tmdb_info=raw_tmdb_info
                )
                if hydrated_crew:
                    payload["crew"] = hydrated_crew
                    payload["directors"] = hydrated_directors
            if not payload.get("studios"):
                studios: List[str] = []
                for raw_studio in list(raw_tmdb_info.get("production_companies") or []) + list(
                    raw_tmdb_info.get("networks") or []
                ):
                    name = (
                        str(raw_studio.get("name") or "").strip()
                        if isinstance(raw_studio, dict)
                        else str(raw_studio or "").strip()
                    )
                    if name and name not in studios:
                        studios.append(name)
                    if len(studios) >= 4:
                        break
                if studios:
                    payload["studios"] = studios
            if not payload.get("genres"):
                genres = [
                    str(g.get("name") or "").strip()
                    for g in (raw_tmdb_info.get("genres") or [])
                    if isinstance(g, dict) and str(g.get("name") or "").strip()
                ][:6]
                if genres:
                    payload["genres"] = genres
            if not payload.get("countries"):
                countries: List[str] = []
                for c in (
                    raw_tmdb_info.get("production_countries")
                    or raw_tmdb_info.get("origin_country")
                    or []
                ):
                    name = (
                        str(c.get("name") or c.get("iso_3166_1") or "").strip()
                        if isinstance(c, dict)
                        else str(c or "").strip()
                    )
                    if name and name not in countries:
                        countries.append(name)
                    if len(countries) >= 4:
                        break
                if countries:
                    payload["countries"] = countries
            if not payload.get("languages"):
                langs: List[str] = []
                for lang in raw_tmdb_info.get("spoken_languages") or []:
                    name = (
                        str(
                            lang.get("name")
                            or lang.get("english_name")
                            or lang.get("iso_639_1")
                            or ""
                        ).strip()
                        if isinstance(lang, dict)
                        else str(lang or "").strip()
                    )
                    if name and name not in langs:
                        langs.append(name)
                    if len(langs) >= 4:
                        break
                if langs:
                    payload["languages"] = langs
            if not payload.get("tagline") and raw_tmdb_info.get("tagline"):
                payload["tagline"] = str(raw_tmdb_info.get("tagline") or "").strip()
            if not payload.get("status") and raw_tmdb_info.get("status"):
                payload["status"] = str(raw_tmdb_info.get("status") or "").strip()
            if not payload.get("imdb_id"):
                ext_ids = raw_tmdb_info.get("external_ids")
                ext_imdb = (
                    str(ext_ids.get("imdb_id") or "").strip()
                    if isinstance(ext_ids, dict)
                    else ""
                )
                imdb_val = str(raw_tmdb_info.get("imdb_id") or ext_imdb or "").strip()
                if imdb_val:
                    payload["imdb_id"] = imdb_val

        # 补充 MoviePilot TmdbChain 演员阵容（含头像与角色名），优先保留带头像条目
        tmdb_credits = self._fetch_portal_credits(payload.get("tmdb_id"), resolved_type)
        raw_cast_credits: List[Dict[str, Any]] = []
        raw_credits_block = raw_tmdb_info.get("credits") if isinstance(raw_tmdb_info, dict) else None
        if isinstance(raw_credits_block, dict):
            for raw_cast in (raw_credits_block.get("cast") or [])[:20]:
                person = self._portal_serialize_person(
                    raw_cast, default_kind="actor", default_role="演员"
                )
                if person:
                    raw_cast_credits.append(person)
        combined_credits = (
            list(tmdb_credits)
            + list(payload.get("credits") or [])
            + raw_cast_credits
        )
        if combined_credits:
            merged_credits: List[Dict[str, Any]] = []
            seen_names: Set[str] = set()
            for person in combined_credits:
                pname = str(person.get("name") or "").strip()
                if not pname or pname in seen_names:
                    continue
                seen_names.add(pname)
                merged_credits.append(person)
                if len(merged_credits) >= 20:
                    break
            payload["credits"] = merged_credits
            payload["actors"] = [p["name"] for p in merged_credits[:16]]

        # 读取 MoviePilot 入库状态与订阅状态（对应 MoviePilot 详情页「已入库」「已订阅」）
        if media is not None:
            media_exists_fn = getattr(chain, "media_exists", None)
            if callable(media_exists_fn):
                try:
                    payload["in_library"] = bool(media_exists_fn(mediainfo=media))
                except Exception as err:
                    logger.debug(f"门户检测入库状态失败：{title} {err}")
            try:
                sub_meta = MetaInfo(title=payload.get("title") or title or "")
                if is_tv and target_season:
                    sub_meta.begin_season = target_season
                sub_chain = SubscribeChain()
                exists_fn = getattr(sub_chain, "exists", None)
                if callable(exists_fn):
                    payload["subscribed"] = bool(
                        exists_fn(mediainfo=media, meta=sub_meta)
                    )
            except Exception as err:
                logger.debug(f"门户检测订阅状态失败：{title} {err}")

        return payload

    async def api_portal_media_detail(self, request: Request) -> Response:
        """返回门户单部影视的完整详情信息（可选按 season 读取对应分集），并附带当前用户的 my_subscribed 状态。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        openid = str((session or {}).get("openid") or "").strip()
        title = str(request.query_params.get("title") or "").strip()
        year = str(request.query_params.get("year") or "").strip()
        media_id = str(request.query_params.get("media_id") or "").strip()
        source = self._media_source(request.query_params.get("media_source"))
        mtype = self._media_type(request.query_params.get("type"))
        raw_season = str(request.query_params.get("season") or "").strip()
        season: Optional[int] = None
        if raw_season:
            try:
                parsed_season = int(raw_season)
                if 1 <= parsed_season <= 99:
                    season = parsed_season
            except ValueError:
                season = None
        if not media_id and not title:
            return self._portal_error("缺少影视标识或片名", 400)
        cache_key = (
            source.value if source is not None else "",
            media_id or title,
            mtype.value if mtype is not None else "",
            season or 0,
        )
        now = time.time()
        if not hasattr(self, "_portal_detail_cache") or self._portal_detail_cache is None:
            self._portal_detail_cache = {}
        detail: Optional[Dict[str, Any]] = None
        with self._lock:
            cached = self._portal_detail_cache.get(cache_key)
            if cached and now - cached[0] <= self.PORTAL_DETAIL_CACHE_TTL:
                detail = cached[1]
        if detail is None:
            detail = await asyncio.to_thread(
                self._fetch_portal_media_detail, title, year, mtype, source, media_id, season
            )
            if detail.get("title"):
                if self._has_cjk(str(detail.get("title") or "")):
                    self._remember_cn_title_cache(
                        self._media_source(detail.get("media_source")) or source,
                        str(detail.get("media_id") or media_id),
                        self._media_type(detail.get("type")) or mtype,
                        str(detail.get("title") or ""),
                        str(detail.get("overview") or ""),
                    )
                with self._lock:
                    if len(self._portal_detail_cache) >= 200:
                        self._portal_detail_cache.clear()
                    self._portal_detail_cache[cache_key] = (time.time(), detail)
        # 详情缓存跨用户共享，my_subscribed 按当前请求用户动态叠加，不写回共享缓存。
        result = dict(detail)
        effective_season = season or result.get("selected_season")
        result["my_subscribed"] = self._is_user_subscribed(
            openid,
            mtype=result.get("type") or mtype,
            media_source=result.get("media_source") or source,
            media_id=result.get("media_id") or media_id,
            season=effective_season,
            title=str(result.get("title") or title),
        )
        return self._portal_ok(result)

    async def api_portal_media_search(self, request: Request) -> Response:
        """搜索 MoviePilot 可订阅的媒体候选，并标注全站订阅状态与当前用户个人订阅状态。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        openid = str((session or {}).get("openid") or "").strip()
        body = await self._portal_read_json(request)
        keyword = str(body.get("keyword") or "").strip()
        if not keyword:
            return self._portal_error("请输入要搜索的片名", 400)
        if len(keyword) > 100:
            return self._portal_error("搜索关键词过长", 400)

        def _search_with_subs() -> Tuple[List[Dict[str, Any]], List[Dict[str, Any]]]:
            cands = self._search_candidates(keyword)
            mp_subs: List[Dict[str, Any]] = []
            try:
                for raw_sub in self._fetch_mp_subscriptions_all(max_items=500):
                    mp_subs.append(self._portal_dump(raw_sub))
            except Exception as err:
                logger.debug(f"搜索结果关联全站订阅状态跳过：{err}")
            return cands, mp_subs

        candidates, mp_subs = await asyncio.to_thread(_search_with_subs)
        user_entries = self._user_subscription_entries(openid)
        mp_media_keys: Set[Tuple[str, str]] = set()
        mp_titles: Set[Tuple[str, str]] = set()
        for sub_data in mp_subs:
            sub_mtype = self._normalize_sub_mtype(sub_data.get("type"))
            sub_mid = str(sub_data.get("media_id") or "").strip()
            sub_name = str(sub_data.get("name") or sub_data.get("keyword") or "").strip().lower()
            if sub_mid:
                mp_media_keys.add((sub_mtype, sub_mid))
            elif sub_name:
                mp_titles.add((sub_mtype, sub_name))

        user_media_keys: Set[Tuple[str, str]] = set()
        for entry in user_entries.values():
            emtype = self._normalize_sub_mtype(entry.get("type"))
            emid = str(entry.get("media_id") or "").strip()
            if emid:
                user_media_keys.add((emtype, emid))

        items: List[Dict[str, Any]] = []
        for candidate in candidates:
            if not candidate:
                continue
            payload = self._portal_candidate_payload(candidate)
            cmtype = self._normalize_sub_mtype(payload.get("type"))
            cmid = str(payload.get("media_id") or "").strip()
            ctitle = str(payload.get("title") or "").strip().lower()
            is_global_sub = (
                (cmtype, cmid) in mp_media_keys
                if cmid
                else (cmtype, ctitle) in mp_titles
            )
            is_my_sub = (cmtype, cmid) in user_media_keys if cmid else False
            payload["subscribed"] = is_global_sub or is_my_sub
            payload["my_subscribed"] = is_my_sub
            items.append(payload)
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
            "subscribed": False,
            "my_subscribed": False,
        }

    async def api_portal_media_subscribe(self, request: Request) -> Response:
        """为当前门户用户添加订阅；若全站已存在（如自动榜单），则同步关联到个人订阅。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        openid = str((session or {}).get("openid") or "").strip()
        username = str((session or {}).get("username") or "").strip()
        body = await self._portal_read_json(request)
        candidate: Dict[str, Any] = {
            "title": str(body.get("title") or "").strip(),
            "year": str(body.get("year") or "").strip(),
            "type": body.get("type"),
            "media_source": body.get("media_source"),
            "media_id": str(body.get("media_id") or "").strip(),
        }
        for opt_key in ("poster", "backdrop", "overview", "vote"):
            if body.get(opt_key) not in (None, ""):
                candidate[opt_key] = body.get(opt_key)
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
        message = await asyncio.to_thread(
            self._add_subscription,
            candidate,
            season,
            openid,
            username,
        )
        added = message.startswith("已添加订阅")
        joined_mine = message.startswith("已加入我的订阅")
        already_mine = message.startswith("订阅已存在")
        exists = already_mine or joined_mine
        my_added = added or joined_mine
        if added and hasattr(self, "_portal_detail_cache") and self._portal_detail_cache:
            with self._lock:
                self._portal_detail_cache.clear()
        return self._portal_ok(
            {
                "added": added,
                "exists": exists,
                "my_added": my_added,
                "already_mine": already_mine,
                "message": message,
            }
        )

    async def api_portal_media_unsubscribe(self, request: Request) -> Response:
        """将影视移出当前用户的个人订阅列表（保留 MoviePilot 全站订阅不变）。"""
        self._ensure_state()
        session, error = self._portal_authenticate(request)
        if error is not None:
            return error
        openid = str((session or {}).get("openid") or "").strip()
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
            and not candidate["media_id"]
        ) or mtype is None:
            return self._portal_error("取消订阅信息不完整", 400)
        season: Optional[int] = None
        if mtype == MediaType.TV:
            raw_season = body.get("season", 1)
            try:
                season = int(raw_season if raw_season not in (None, "") else 1)
            except (TypeError, ValueError):
                return self._portal_error("季数无效", 400)
            if season < 1 or season > 99:
                return self._portal_error("季号超出范围，请使用 1-99 之间的季数", 400)

        removed = await asyncio.to_thread(
            self._remove_user_subscription,
            openid,
            mtype=mtype,
            media_source=source,
            media_id=candidate["media_id"],
            season=season,
            title=candidate["title"],
        )
        site_exists = await asyncio.to_thread(
            self._mp_subscription_exists,
            mtype=mtype,
            media_id=candidate["media_id"],
            season=season,
            title=candidate["title"],
        )
        site_subscribed = (
            bool(site_exists)
            if site_exists is not None
            else bool(body.get("subscribed", True))
        )
        label = self._format_result_label(candidate, season)
        if removed:
            message = (
                f"已移出我的订阅（全站追更保留）：{label}"
                if site_subscribed
                else f"已移出我的订阅：{label}"
            )
        else:
            message = f"当前未在我的订阅列表中：{label}"
        return self._portal_ok(
            {
                "removed": removed,
                "subscribed": site_subscribed,
                "my_subscribed": False,
                "message": message,
            }
        )

    def _portal_emby_configs(self) -> List[Dict[str, str]]:
        """返回已启用的 Emby 媒体服务器配置，若无则回退到其他媒体服务器。"""
        configs = self._portal_media_server_configs_raw()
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
        def _load_libraries() -> List[Tuple[Dict[str, str], List[Any]]]:
            chain = MediaServerChain()
            loaded: List[Tuple[Dict[str, str], List[Any]]] = []
            for config in self._portal_emby_configs():
                name = config["name"]
                try:
                    libs = chain.librarys(server=name) or []
                except Exception as err:
                    logger.warning(f"门户读取媒体库失败：{name} {err}")
                    libs = []
                loaded.append((config, libs))
            return loaded

        servers: List[Dict[str, Any]] = []
        for config, libraries in await asyncio.to_thread(_load_libraries):
            name = config["name"]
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
        count = max(1, min(count, 100))
        def _load_latest() -> List[Tuple[str, List[Any]]]:
            configs = [
                config
                for config in self._portal_emby_configs()
                if not server_filter or config["name"] == server_filter
            ]
            chain = MediaServerChain()
            loaded: List[Tuple[str, List[Any]]] = []
            for config in configs:
                name = config["name"]
                try:
                    found = chain.latest(name, count=count) or []
                except Exception as err:
                    logger.warning(f"门户读取最近入库失败：{name} {err}")
                    found = []
                loaded.append((name, found))
            return loaded

        items: List[Dict[str, Any]] = []
        for name, found in await asyncio.to_thread(_load_latest):
            for item in found:
                items.append(self._portal_emby_play_payload(item, name))
        return self._portal_ok(
            {
                "items": items,
                "count": count,
                "has_more": len(items) >= count and count < 100,
            }
        )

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
            page = await asyncio.to_thread(
                MediaServerChain().browse_items,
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
            found = await asyncio.to_thread(
                MediaServerChain().search_library,
                keyword=keyword,
                limit=limit,
                server=server,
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
