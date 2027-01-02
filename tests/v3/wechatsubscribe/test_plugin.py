"""公众号订阅插件的消息分发、候选订阅与推送测试。"""

import asyncio
import base64
import hashlib
import json
import re
import time
from types import SimpleNamespace
from typing import Any, Dict, List, Optional, Tuple
from urllib.parse import parse_qs, urlparse

from app.plugins.wechatsubscribe import WechatSubscribe
from app.schemas.types import MediaSource, MediaType


def _make_plugin(
    *,
    openids: tuple = ("openid-1",),
    max_results: int = 5,
    appid: str = "",
    appsecret: str = "",
    wechat_proxy: str = "",
    wechat_use_system_proxy: bool = False,
    wizarr_url: str = "",
    wizarr_api_key: str = "",
    wizarr_public_url: str = "",
    wizarr_server_ids: tuple = (),
    wizarr_expires_days: int = 7,
    wizarr_duration: str = "unlimited",
    emby_register_code: str = "REGCODE",
    emby_notify: bool = True,
    emby_notify_openid: str = "",
    emby_auto_authorize: bool = True,
    welcome_reply: str = "",
) -> WechatSubscribe:
    """构造不触发宿主插件初始化的测试实例。"""
    plugin = object.__new__(WechatSubscribe)
    plugin._enabled = True
    plugin._token = "test-token"
    plugin._appid = appid
    plugin._appsecret = appsecret
    plugin._wechat_proxy = wechat_proxy
    plugin._wechat_use_system_proxy = wechat_use_system_proxy
    plugin._openids = set(openids)
    plugin._max_results = max_results
    plugin._wizarr_url = wizarr_url
    plugin._wizarr_api_key = wizarr_api_key
    plugin._wizarr_public_url = wizarr_public_url
    plugin._wizarr_server_ids = tuple(wizarr_server_ids)
    plugin._wizarr_expires_days = wizarr_expires_days
    plugin._wizarr_duration = wizarr_duration
    plugin._emby_register_code = emby_register_code
    plugin._emby_notify = emby_notify
    plugin._emby_notify_openid = emby_notify_openid
    plugin._emby_auto_authorize = emby_auto_authorize
    plugin._welcome_reply = welcome_reply
    plugin._init_runtime_state()
    plugin.get_data = lambda key: None
    plugin.save_data = lambda key, value: None
    return plugin


def _message(content: str, *, openid: str = "openid-1", msg_id: str = "1") -> Dict[str, str]:
    """构造一条公众号文本消息。"""
    return {
        "ToUserName": "gh_official",
        "FromUserName": openid,
        "CreateTime": "1700000000",
        "MsgType": "text",
        "Content": content,
        "MsgId": msg_id,
    }


def _candidate(title: str, *, media_id: str = "100", mtype: MediaType = MediaType.TV,
               source: MediaSource = MediaSource.TMDB, seasons: int = 2) -> SimpleNamespace:
    """构造宿主搜索返回的媒体候选替身。"""
    return SimpleNamespace(
        title=title,
        year="2023",
        type=mtype,
        media_source=source,
        media_id=media_id,
        number_of_seasons=seasons,
    )


class _MetaStub:
    """隔离宿主元数据解析的轻量替身。"""

    def __init__(self, title: Any = None, **_: Any) -> None:
        self.title = str(title or "")


class _SubscriberStub:
    """记录订阅参数的订阅链替身。"""

    def __init__(self, result: tuple = (1, "新增订阅成功")) -> None:
        self.result = result
        self.calls: List[Dict[str, Any]] = []

    def add(self, **kwargs: Any) -> tuple:
        self.calls.append(kwargs)
        return self.result


def test_unauthorized_openid_is_silently_ignored_but_can_get_id() -> None:
    """未授权用户发普通消息或搜索时静默忽略，但仍可查看自己的 OpenID。"""
    plugin = _make_plugin(openids=("openid-1",))
    plain = plugin._dispatch_message(_message("你好", openid="stranger"))
    assert plain == {"silent": True}

    denied = plugin._dispatch_message(_message("搜 三体", openid="stranger", msg_id="d1"))
    assert denied == {"silent": True}

    selected = plugin._dispatch_message(_message("1", openid="stranger", msg_id="d2"))
    assert selected == {"silent": True}

    whoami = plugin._dispatch_message(_message("/id", openid="stranger", msg_id="2"))
    assert whoami["reply"] == "你的 OpenID：stranger"


def test_custom_menu_click_events(monkeypatch) -> None:
    """自定义菜单 CLICK 事件按 EventKey 响应，WX_EMBY 仍需输入认证码。"""
    plugin = _make_plugin(
        openids=("openid-1",),
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_register_code="REGCODE",
    )

    def _click(key: str, openid: str = "openid-1", ts: str = "1") -> Dict[str, Any]:
        return {
            "ToUserName": "gh_official",
            "FromUserName": openid,
            "CreateTime": ts,
            "MsgType": "event",
            "Event": "CLICK",
            "EventKey": key,
        }

    search_prompt = plugin._dispatch_message(_click("WX_SEARCH", ts="c1"))
    assert "搜 片名" in search_prompt["reply"]
    denied_search = plugin._dispatch_message(
        _click("WX_SEARCH", openid="stranger", ts="c2")
    )
    assert denied_search == {"silent": True}

    emby_prompt = plugin._dispatch_message(_click("WX_EMBY", ts="c3"))
    assert "认证码" in emby_prompt["reply"]
    assert "job" not in emby_prompt
    assert plugin._has_pending_emby_auth("openid-1") is True

    verified = plugin._dispatch_message(_message("REGCODE", msg_id="c4"))
    assert "job" in verified

    whoami = plugin._dispatch_message(_click("WX_ID", openid="stranger", ts="c5"))
    assert whoami["reply"] == "你的 OpenID：stranger"

    help_result = plugin._dispatch_message(_click("WX_HELP", ts="c6"))
    assert "公众号订阅使用说明" in help_result["reply"]


def test_duplicate_message_id_is_ignored() -> None:
    """同一 MsgId 的微信重试消息不会重复处理。"""
    plugin = _make_plugin()
    first = plugin._dispatch_message(_message("搜 三体", msg_id="dup-1"))
    second = plugin._dispatch_message(_message("搜 三体", msg_id="dup-1"))
    assert "job" in first
    assert second == {"silent": True}


def test_multiple_candidates_require_selection_and_accept_season(
    monkeypatch,
) -> None:
    """多个候选先返回编号列表，选择编号后可指定季数订阅。"""
    import app.plugins.wechatsubscribe as plugin_module

    chain = SimpleNamespace(
        search_medias=lambda meta, media_source: [
            _candidate("三体", media_id="101"),
            _candidate("三体 剧版", media_id="102", seasons=3),
        ]
    )
    subscriber = _SubscriberStub()
    monkeypatch.setattr(plugin_module, "MetaInfo", _MetaStub)
    monkeypatch.setattr(plugin_module, "MediaChain", lambda: chain)
    monkeypatch.setattr(plugin_module, "SubscribeChain", lambda: subscriber)

    plugin = _make_plugin()
    dispatched = plugin._dispatch_message(_message("搜 三体 第二季"))
    assert "job" in dispatched
    result = dispatched["job"]()
    assert "找到 2 个结果" in result
    assert "1. 三体 (2023) [电视剧]" in result
    assert "2. 三体 剧版 (2023) [电视剧] 共3季" in result

    selected = plugin._dispatch_message(_message("1 3", msg_id="2"))
    assert "job" in selected
    selected["job"]()
    call = subscriber.calls[0]
    assert call["title"] == "三体"
    assert call["media_source"] == MediaSource.TMDB
    assert call["media_id"] == "101"
    assert call["mtype"] == MediaType.TV
    assert call["season"] == 3
    assert call["exist_ok"] is True

    # 候选选择后立即清除，重复回复编号不会再次订阅
    repeated = plugin._dispatch_message(_message("1", msg_id="3"))
    assert "reply" in repeated and "没有待选择" in repeated["reply"]


def test_expired_candidate_list_requires_new_search() -> None:
    """候选列表超过 2 分钟后回复编号提示重新搜索。"""
    plugin = _make_plugin()
    plugin._pending["openid-1"] = {
        "time": time.time() - WechatSubscribe.PENDING_TTL - 1,
        "candidates": [
            {
                "media_source": MediaSource.TMDB,
                "media_id": "101",
                "title": "三体",
                "year": "2023",
                "mtype": MediaType.TV,
                "seasons": 3,
            }
        ],
        "season": None,
    }
    dispatched = plugin._dispatch_message(_message("1", msg_id="expired"))
    assert "没有待选择的搜索结果" in dispatched["reply"]


def test_single_result_adds_movie_without_season(monkeypatch) -> None:
    """唯一电影结果直接订阅且不传季号。"""
    import app.plugins.wechatsubscribe as plugin_module

    chain = SimpleNamespace(
        search_medias=lambda meta, media_source: [
            _candidate("沙丘", media_id="202", mtype=MediaType.MOVIE, seasons=0)
        ]
    )
    subscriber = _SubscriberStub()
    monkeypatch.setattr(plugin_module, "MetaInfo", _MetaStub)
    monkeypatch.setattr(plugin_module, "MediaChain", lambda: chain)
    monkeypatch.setattr(plugin_module, "SubscribeChain", lambda: subscriber)

    plugin = _make_plugin()
    dispatched = plugin._dispatch_message(_message("搜 沙丘"))
    result = dispatched["job"]()
    assert "已添加订阅：沙丘 (2023)" in result
    call = subscriber.calls[0]
    assert "season" not in call
    assert call["mtype"] == MediaType.MOVIE


def test_existing_subscription_message_is_reported(monkeypatch) -> None:
    """宿主返回订阅已存在时用明确文案回应。"""
    import app.plugins.wechatsubscribe as plugin_module

    chain = SimpleNamespace(
        search_medias=lambda meta, media_source: [
            _candidate("沙丘", media_id="202", mtype=MediaType.MOVIE, seasons=0)
        ]
    )
    subscriber = _SubscriberStub(result=(1, "订阅已存在"))
    monkeypatch.setattr(plugin_module, "MetaInfo", _MetaStub)
    monkeypatch.setattr(plugin_module, "MediaChain", lambda: chain)
    monkeypatch.setattr(plugin_module, "SubscribeChain", lambda: subscriber)

    plugin = _make_plugin()
    result = plugin._dispatch_message(_message("搜 沙丘"))["job"]()
    assert result.startswith("订阅已存在：")


def test_result_command_returns_recent_result() -> None:
    """「结果」指令返回最近一次异步处理结果。"""
    plugin = _make_plugin()
    plugin._remember_result("openid-1", "已添加订阅：三体")
    dispatched = plugin._dispatch_message(_message("结果", msg_id="r1"))
    assert dispatched["reply"] == "已添加订阅：三体"


def test_result_command_reports_running_job() -> None:
    """后台任务尚未完成时发送「结果」提示继续等待。"""
    plugin = _make_plugin()
    plugin._mark_job_started("openid-1")
    dispatched = plugin._dispatch_message(_message("结果", msg_id="r1"))
    assert "还在处理中" in dispatched["reply"]


def test_classic_search_fallback_uses_douban(monkeypatch) -> None:
    """TMDB 无结果时回退豆瓣来源。"""
    import app.plugins.wechatsubscribe as plugin_module

    calls: List[Any] = []

    def search_medias(meta, media_source):
        calls.append(media_source)
        if media_source == MediaSource.TMDB:
            return []
        return [_candidate("三体", media_id="douban-1", source=MediaSource.Douban)]

    chain = SimpleNamespace(search_medias=search_medias)
    monkeypatch.setattr(plugin_module, "MetaInfo", _MetaStub)
    monkeypatch.setattr(plugin_module, "MediaChain", lambda: chain)

    plugin = _make_plugin()
    candidates = plugin._search_candidates("三体")
    assert [source for source in calls] == [MediaSource.TMDB, MediaSource.Douban]
    assert candidates[0]["media_source"] == MediaSource.Douban


def test_emby_notification_poll_reports_new_users_once(monkeypatch) -> None:
    """轮询 Wizarr 用户列表，首次只建立基线，之后新用户通知一次。"""
    import app.plugins.wechatsubscribe as plugin_module

    responses: List[Dict[str, Any]] = [
        {"users": [
            {"id": 1, "username": "old", "server": "Emby", "server_type": "emby",
             "email": "", "expires": None, "created_at": ""},
        ]},
        {"users": [
            {"id": 1, "username": "old", "server": "Emby", "server_type": "emby",
             "email": "", "expires": None, "created_at": ""},
            {"id": 2, "username": "newbie", "server": "Emby", "server_type": "emby",
             "email": "new@example.com", "expires": None,
             "created_at": "2026-12-29T06:00:00+00:00"},
        ]},
        {"users": [
            {"id": 1, "username": "old", "server": "Emby", "server_type": "emby",
             "email": "", "expires": None, "created_at": ""},
            {"id": 2, "username": "newbie", "server": "Emby", "server_type": "emby",
             "email": "new@example.com", "expires": None,
             "created_at": "2026-12-29T06:00:00+00:00"},
        ]},
    ]

    class _UsersHttpStub:
        """返回预置的 Wizarr 用户列表。"""

        def __init__(self, **kwargs: Any) -> None:
            pass

        def get_res(self, url: str) -> _FakeResponse:
            if url == "http://wizarr:5690/api/invitations":
                return _FakeResponse({"invitations": []})
            assert url == "http://wizarr:5690/api/users"
            return _FakeResponse(responses.pop(0))

    monkeypatch.setattr(plugin_module, "RequestUtils", _UsersHttpStub)
    plugin = _make_plugin(
        appid="wx-app",
        appsecret="wx-secret",
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_notify=True,
        emby_notify_openid="admin-openid",
    )
    store: Dict[str, Any] = {}
    monkeypatch.setattr(plugin, "get_data", lambda key: store.get(key))
    monkeypatch.setattr(
        plugin, "save_data", lambda key, value: store.__setitem__(key, value)
    )
    post_calls: List[Dict[str, Any]] = []
    monkeypatch.setattr(
        plugin, "post_message", lambda **kwargs: post_calls.append(kwargs)
    )
    send_calls: List[tuple] = []
    monkeypatch.setattr(
        plugin,
        "_send_custom_message",
        lambda target, text: send_calls.append((target, text)) or True,
    )

    plugin.poll_emby_registrations()
    assert post_calls == []
    assert send_calls == []
    assert store["emby_seen_users"]["ids"] == ["1"]

    plugin.poll_emby_registrations()
    assert len(post_calls) == 1
    assert post_calls[0]["mtype"].value == "插件"
    assert post_calls[0]["title"] == "Emby 新用户注册通知"
    assert "newbie" in post_calls[0]["text"]
    assert "new@example.com" in post_calls[0]["text"]
    assert len(send_calls) == 1
    assert send_calls[0][0] == "admin-openid"
    assert "newbie" in send_calls[0][1]
    assert store["emby_seen_users"]["ids"] == ["1", "2"]
    assert plugin._get_last_result("admin-openid") is not None

    # 同一批用户不会重复通知
    plugin.poll_emby_registrations()
    assert len(post_calls) == 1
    assert len(send_calls) == 1


def test_get_service_registers_notification_poll() -> None:
    """启用 Wizarr 注册通知时注册周期轮询服务。"""
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_notify=True,
    )
    services = plugin.get_service()
    assert len(services) == 1
    service = services[0]
    assert service["id"] == "WechatSubscribe.EmbyRegisterNotify"
    assert service["func"] == plugin.poll_emby_registrations
    assert service["trigger"].interval.total_seconds() == 60

    plugin._emby_notify = False
    assert len(plugin.get_service()) == 1
    plugin._emby_auto_authorize = False
    assert plugin.get_service() == []
    plugin._emby_auto_authorize = True
    plugin._wizarr_api_key = ""
    assert plugin.get_service() == []


def test_notify_test_button_and_api(monkeypatch) -> None:
    """插件详情页和配置页提供测试通知按钮，接口可向管理员发送测试通知。"""
    plugin = _make_plugin(
        appid="wx-app",
        appsecret="wx-secret",
        emby_notify_openid="admin-openid",
    )
    def _collect_buttons(nodes: List[Any]) -> List[Dict[str, Any]]:
        found: List[Dict[str, Any]] = []
        for node in nodes:
            if not isinstance(node, dict):
                continue
            if node.get("component") == "VBtn":
                found.append(node)
            content = node.get("content")
            if isinstance(content, list):
                found.extend(_collect_buttons(content))
        return found

    page_buttons = _collect_buttons(plugin.get_page() or [])
    form_buttons = _collect_buttons(plugin.get_form()[0] or [])
    for buttons in (page_buttons, form_buttons):
        assert any(
            btn.get("events", {}).get("click", {}).get("api")
            == "plugin/WechatSubscribe/notify/test"
            for btn in buttons
        )
    apis = plugin.get_api()
    api = next(item for item in apis if item["path"] == "/notify/test")
    assert api["methods"] == ["POST"]
    assert api["auth"] == "bear"

    post_calls: List[Dict[str, Any]] = []
    monkeypatch.setattr(
        plugin, "post_message", lambda **kwargs: post_calls.append(kwargs)
    )
    send_calls: List[tuple] = []
    monkeypatch.setattr(
        plugin,
        "_send_custom_message",
        lambda target, text: send_calls.append((target, text)) or True,
    )
    result = plugin.api_notify_test()
    assert result["success"] is True
    assert "公众号客服消息已发送" in result["message"]
    assert post_calls[0]["title"] == "公众号订阅测试通知"
    assert send_calls[0][0] == "admin-openid"
    assert "测试通知" in send_calls[0][1]


def test_notify_test_reports_missing_openid(monkeypatch) -> None:
    """未配置通知 OpenID 时返回明确失败原因。"""
    plugin = _make_plugin(appid="wx-app", appsecret="wx-secret")
    monkeypatch.setattr(plugin, "post_message", lambda **kwargs: None)
    result = plugin.api_notify_test()
    assert result["success"] is False
    assert "未配置" in result["message"]


def test_get_api_exposes_anonymous_callback() -> None:
    """回调路由允许匿名访问并在端点内验签。"""
    plugin = _make_plugin()
    apis = plugin.get_api()
    callback = next(item for item in apis if item["path"] == "/callback")
    assert callback["allow_anonymous"] is True
    assert set(callback["methods"]) == {"GET", "POST"}


class _FakeRequest:
    """模拟 FastAPI Request 的最小字段。"""

    def __init__(self, method: str, query: Dict[str, str], body: bytes = b"") -> None:
        self.method = method
        self.query_params = query
        self._body = body

    async def body(self) -> bytes:
        return self._body


def _signed_query(token: str, **extra: str) -> Dict[str, str]:
    """生成带微信签名的查询参数。"""
    timestamp, nonce = "1700000000", "n1"
    signature = hashlib.sha1(
        "".join(sorted([token, timestamp, nonce])).encode("utf-8")
    ).hexdigest()
    return {"signature": signature, "timestamp": timestamp, "nonce": nonce, **extra}


def test_callback_get_verifies_signature_and_returns_echostr() -> None:
    """GET 请求验签通过后原样返回 echostr。"""
    plugin = _make_plugin()
    request = _FakeRequest("GET", _signed_query("test-token", echostr="hello"))
    response = asyncio.run(plugin.api_callback(request))
    assert response.status_code == 200
    assert response.body == b"hello"

    bad = _FakeRequest("GET", {"signature": "bad", "timestamp": "1", "nonce": "2", "echostr": "x"})
    response = asyncio.run(plugin.api_callback(bad))
    assert response.status_code == 403


def test_callback_post_replies_xml_for_id_command() -> None:
    """POST 文本消息使用 /id 可得到被动回复 XML。"""
    plugin = _make_plugin()
    body = (
        "<xml>"
        "<ToUserName><![CDATA[gh_official]]></ToUserName>"
        "<FromUserName><![CDATA[openid-1]]></FromUserName>"
        "<CreateTime>1700000000</CreateTime>"
        "<MsgType><![CDATA[text]]></MsgType>"
        "<Content><![CDATA[/id]]></Content>"
        "<MsgId>42</MsgId>"
        "</xml>"
    ).encode("utf-8")
    request = _FakeRequest("POST", _signed_query("test-token"), body)
    response = asyncio.run(plugin.api_callback(request))
    assert response.status_code == 200
    text = response.body.decode("utf-8")
    assert "<ToUserName><![CDATA[openid-1]]></ToUserName>" in text
    assert "你的 OpenID：openid-1" in text


class _FakeResponse:
    """最小 HTTP 响应替身。"""

    def __init__(self, payload: Dict[str, Any], status_code: int = 200) -> None:
        self._payload = payload
        self.status_code = status_code

    def json(self) -> Dict[str, Any]:
        return self._payload


class _FakeRequestUtils:
    """模拟宿主 RequestUtils 的 token 与客服消息调用。"""

    token_requests: List[str] = []
    sends: List[Dict[str, Any]] = []

    def __init__(self, **_: Any) -> None:
        pass

    def get_res(self, url: str) -> _FakeResponse:
        type(self).token_requests.append(url)
        return _FakeResponse({"access_token": "wx-token", "expires_in": 7200})

    def post_res(self, url: str, **kwargs: Any) -> _FakeResponse:
        type(self).sends.append({"url": url, **kwargs})
        return _FakeResponse({"errcode": 0, "errmsg": "ok"})


def test_custom_message_push_uses_cached_token(monkeypatch) -> None:
    """配置 AppID/AppSecret 后通过客服消息接口推送结果。"""
    import app.plugins.wechatsubscribe as plugin_module

    _FakeRequestUtils.token_requests = []
    _FakeRequestUtils.sends = []
    monkeypatch.setattr(plugin_module, "RequestUtils", _FakeRequestUtils)
    plugin = _make_plugin(appid="wx-app", appsecret="wx-secret")

    assert plugin._send_custom_message("openid-1", "已添加订阅：三体") is True
    assert plugin._send_custom_message("openid-1", "重复使用缓存 token") is True
    assert len(_FakeRequestUtils.token_requests) == 1
    token_query = parse_qs(urlparse(_FakeRequestUtils.token_requests[0]).query)
    assert token_query["appid"] == ["wx-app"]
    assert token_query["secret"] == ["wx-secret"]
    assert len(_FakeRequestUtils.sends) == 2
    send = _FakeRequestUtils.sends[0]
    assert send["json"]["touser"] == "openid-1"
    assert send["json"]["msgtype"] == "text"
    assert send["json"]["text"]["content"] == "已添加订阅：三体"


def test_init_plugin_parses_config_and_limits() -> None:
    """配置解析支持多种分隔符，并初始化 Wizarr 相关配置。"""
    plugin = object.__new__(WechatSubscribe)
    plugin.init_plugin({
        "enabled": False,
        "token": "  tok  ",
        "openids": "id-1, id-2\nid-3；id-4",
        "max_results": "99",
        "wizarr_url": " http://wizarr:5690/ ",
        "wizarr_api_key": " wiz-key ",
        "wizarr_public_url": " https://join.example.com/ ",
        "wizarr_server_ids": "2, 3;x",
        "wizarr_expires_days": "30",
        "wizarr_duration": "30",
        "emby_register_code": " CODE123 ",
        "emby_notify": False,
        "emby_notify_openid": " admin-openid ",
        "emby_auto_authorize": False,
        "welcome_reply": " 欢迎关注 ",
    })
    try:
        assert plugin._token == "tok"
        assert plugin._openids == {"id-1", "id-2", "id-3", "id-4"}
        assert plugin._max_results == 10
        assert plugin._wizarr_url == "http://wizarr:5690"
        assert plugin._wizarr_api_key == "wiz-key"
        assert plugin._wizarr_public_url == "https://join.example.com"
        assert plugin._wizarr_server_ids == (2, 3)
        assert plugin._wizarr_expires_days == 30
        assert plugin._wizarr_duration == "30"
        assert plugin._emby_register_code == "CODE123"
        assert plugin._emby_notify is False
        assert plugin._emby_notify_openid == "admin-openid"
        assert plugin._emby_auto_authorize is False
        assert plugin._welcome_reply == "欢迎关注"
        assert plugin.get_state() is False
    finally:
        plugin.stop_service()


def test_wechat_api_uses_configured_proxy(monkeypatch) -> None:
    """获取 access_token 和发送客服消息时使用配置的代理地址。"""
    import app.plugins.wechatsubscribe as plugin_module

    seen: List[Dict[str, Any]] = []

    class _ProxyHttp:
        """记录 RequestUtils 初始化参数并返回成功响应。"""

        def __init__(self, **kwargs: Any) -> None:
            seen.append(kwargs)

        def get_res(self, url: str) -> _FakeResponse:
            return _FakeResponse({"access_token": "token-1", "expires_in": 7200})

        def post_res(self, url: str, **kwargs: Any) -> _FakeResponse:
            return _FakeResponse({"errcode": 0})

    monkeypatch.setattr(plugin_module, "RequestUtils", _ProxyHttp)
    plugin = _make_plugin(
        appid="wx-app",
        appsecret="wx-secret",
        wechat_proxy="1.2.3.4:7890",
    )
    plugin._get_access_token()
    assert plugin._send_custom_message("openid-1", "hi") is True
    expected = {"http": "http://1.2.3.4:7890", "https": "http://1.2.3.4:7890"}
    assert seen[0]["proxies"] == expected
    assert seen[1]["proxies"] == expected


def test_unlisted_openid_can_request_emby_registration_with_code() -> None:
    """不在订阅白名单的粉丝也能凭认证码申请 Emby 注册链接。"""
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_register_code="REGCODE",
    )
    prompt = plugin._dispatch_message(
        _message("/emby注册", openid="stranger", msg_id="e1")
    )
    assert "认证码" in prompt["reply"]
    assert "job" not in prompt
    verified = plugin._dispatch_message(
        _message("REGCODE", openid="stranger", msg_id="e2")
    )
    assert "job" in verified
    assert plugin._is_allowed("stranger") is False


def test_emby_command_without_wizarr_returns_hint() -> None:
    """/emby 未配置 Wizarr 时提示管理员配置。"""
    plugin = _make_plugin()
    dispatched = plugin._dispatch_message(_message("/emby"))
    assert "尚未配置" in dispatched["reply"]
    assert "job" not in dispatched


def test_emby_command_requires_code_before_creating_invite(monkeypatch) -> None:
    """发送 /emby 后必须先通过认证码，认证通过才返回后台任务。"""
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_register_code="REGCODE",
    )
    prompt = plugin._dispatch_message(_message("/emby", msg_id="e1"))
    assert "认证码" in prompt["reply"]
    assert "job" not in prompt

    wrong = plugin._dispatch_message(_message("WRONG", msg_id="e2"))
    assert "认证码错误" in wrong["reply"]
    assert "job" not in wrong

    ok = plugin._dispatch_message(_message("REGCODE", msg_id="e3"))
    assert "job" in ok

    # 也支持直接带认证码发送，且认证通过后清除等待状态
    plugin._start_emby_auth("openid-1")
    direct = plugin._dispatch_message(_message("/emby REGCODE", msg_id="e4"))
    assert "job" in direct
    assert plugin._has_pending_emby_auth("openid-1") is False


def test_emby_command_requires_configured_auth_code() -> None:
    """未配置认证码时禁用 Emby 注册，避免任意白名单用户领取链接。"""
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_register_code="",
    )
    prompted = plugin._dispatch_message(_message("/emby"))
    assert "尚未配置认证码" in prompted["reply"]
    assert "job" not in prompted
    direct = plugin._dispatch_message(_message("/emby anything", msg_id="2"))
    assert "尚未配置认证码" in direct["reply"]


def test_emby_auth_code_attempts_are_rate_limited() -> None:
    """连续输错认证码达到上限后锁定，避免暴力猜测。"""
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_register_code="REGCODE",
    )
    plugin._start_emby_auth("openid-1")
    for attempt in range(5):
        result = plugin._dispatch_message(_message("WRONG", msg_id=f"w{attempt}"))
        assert "认证码错误" in result["reply"] or "上限" in result["reply"]
    locked = plugin._dispatch_message(_message("REGCODE", msg_id="locked"))
    assert "过多" in locked["reply"]
    assert "job" not in locked


def test_emby_command_accepts_slash_combined_forms(monkeypatch) -> None:
    """/emby注册、/注册 等带斜杠写法与组合写法都能进入认证流程。"""
    import app.plugins.wechatsubscribe as plugin_module

    class _NoNetworkHttp:
        """本用例不应访问 Wizarr。"""

        def __init__(self, **kwargs: Any) -> None:
            pass

        def get_res(self, url: str) -> _FakeResponse:
            raise AssertionError(url)

    monkeypatch.setattr(plugin_module, "RequestUtils", _NoNetworkHttp)
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_register_code="REGCODE",
    )

    for index, command in enumerate(("/emby注册", "/注册", "/emby 注册")):
        result = plugin._dispatch_message(_message(command, msg_id=f"c{index}"))
        assert "认证码" in result["reply"], (command, result)
        assert "job" not in result
        plugin._emby_auth_pending.clear()

    direct = plugin._dispatch_message(_message("/emby注册 REGCODE", msg_id="c-direct"))
    assert "job" in direct


def test_subscribe_event_welcome_reply_is_configurable() -> None:
    """关注事件默认不自动回复，配置欢迎语后按配置文本回复。"""
    event = {
        "ToUserName": "gh_official",
        "FromUserName": "openid-1",
        "CreateTime": "1700000000",
        "MsgType": "event",
        "Event": "subscribe",
    }
    default_plugin = _make_plugin()
    assert default_plugin._dispatch_message(dict(event)) == {"silent": True}

    custom_plugin = _make_plugin(welcome_reply="欢迎来到我的 Emby")
    result = custom_plugin._dispatch_message(dict(event, CreateTime="1700000001"))
    assert result == {"reply": "欢迎来到我的 Emby"}


def test_emby_command_creates_single_use_wizarr_invite(monkeypatch) -> None:
    """配置 Wizarr 后自动选择 Emby 服务器并创建单人邀请链接。"""
    import app.plugins.wechatsubscribe as plugin_module

    captured: List[Any] = []

    class _WizarrHttpStub:
        """模拟 Wizarr REST API。"""

        def __init__(self, **kwargs: Any) -> None:
            self.kwargs = kwargs

        def get_res(self, url: str) -> _FakeResponse:
            captured.append(("GET", url, self.kwargs))
            return _FakeResponse({
                "servers": [
                    {"id": 3, "name": "Emby", "server_type": "emby", "verified": True},
                ]
            })

        def post_res(self, url: str, **kwargs: Any) -> _FakeResponse:
            captured.append(("POST", url, self.kwargs, kwargs))
            return _FakeResponse(
                {
                    "message": "Invitation created successfully",
                    "invitation": {
                        "id": 1,
                        "code": "ABC123",
                        "url": "/j/ABC123",
                        "expires": "2027-01-05T00:00:00+00:00",
                    },
                },
                status_code=201,
            )

    monkeypatch.setattr(plugin_module, "RequestUtils", _WizarrHttpStub)
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        wizarr_public_url="https://join.example.com",
    )
    store: Dict[str, Any] = {}
    plugin.get_data = lambda key: store.get(key)
    plugin.save_data = lambda key, value: store.__setitem__(key, value)
    dispatched = plugin._dispatch_message(_message("/emby REGCODE"))
    assert "job" in dispatched
    result = dispatched["job"]()

    assert "限 1 人使用" in result
    assert "https://join.example.com/j/ABC123" in result
    assert "7 天内有效" in result
    assert "账号长期有效" in result
    assert captured[0][0] == "GET"
    assert captured[0][1] == "http://wizarr:5690/api/servers"
    assert captured[0][2]["headers"]["X-API-Key"] == "wiz-key"
    assert captured[1][0] == "POST"
    assert captured[1][1] == "http://wizarr:5690/api/invitations"
    assert captured[1][2]["headers"]["Content-Type"] == "application/json"
    payload = captured[1][3]["json"]
    assert payload["server_ids"] == [3]
    assert payload["expires_in_days"] == 7
    assert payload["duration"] == "unlimited"
    assert payload["unlimited"] is False
    assert payload["label"] == "公众号 openid-1"
    assert store["emby_invitation_codes"]["ABC123"]["openid"] == "openid-1"


def test_emby_command_uses_configured_server_ids(monkeypatch) -> None:
    """配置了 Wizarr 服务器 ID 时无需请求服务器列表。"""
    import app.plugins.wechatsubscribe as plugin_module

    methods: List[str] = []

    class _WizarrHttpStub:
        """只响应创建邀请请求。"""

        def __init__(self, **kwargs: Any) -> None:
            pass

        def get_res(self, url: str) -> _FakeResponse:
            methods.append("GET")
            return _FakeResponse({"error": "unexpected"}, status_code=500)

        def post_res(self, url: str, **kwargs: Any) -> _FakeResponse:
            methods.append("POST")
            return _FakeResponse(
                {"invitation": {"id": 2, "code": "XYZ789", "url": "/j/XYZ789"}},
                status_code=201,
            )

    monkeypatch.setattr(plugin_module, "RequestUtils", _WizarrHttpStub)
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        wizarr_server_ids=(9,),
        wizarr_expires_days=30,
        wizarr_duration="30",
    )
    result = plugin._register_emby("openid-1")
    assert methods == ["POST"]
    assert "http://wizarr:5690/j/XYZ789" in result
    assert "30 天内有效" in result
    assert "账号有效期 30 天" in result


def test_emby_command_reports_wizarr_errors(monkeypatch) -> None:
    """Wizarr 鉴权失败或无 Emby 服务器时返回可读错误，不泄露 API Key。"""
    import app.plugins.wechatsubscribe as plugin_module

    class _AuthFailedHttp:
        """模拟 API Key 无效。"""

        def __init__(self, **kwargs: Any) -> None:
            pass

        def get_res(self, url: str) -> _FakeResponse:
            return _FakeResponse({"error": "Unauthorized"}, status_code=401)

    monkeypatch.setattr(plugin_module, "RequestUtils", _AuthFailedHttp)
    plugin = _make_plugin(
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="secret-wiz-key",
    )
    result = plugin._register_emby("openid-1")
    assert result.startswith("获取 Emby 注册链接失败")
    assert "API Key 无效" in result
    assert "secret-wiz-key" not in result

    class _NoEmbyHttp:
        """模拟 Wizarr 只有非 Emby 服务器。"""

        def __init__(self, **kwargs: Any) -> None:
            pass

        def get_res(self, url: str) -> _FakeResponse:
            return _FakeResponse({
                "servers": [
                    {"id": 1, "name": "Jellyfin", "server_type": "jellyfin", "verified": True},
                ]
            })

    monkeypatch.setattr(plugin_module, "RequestUtils", _NoEmbyHttp)
    result = plugin._register_emby("openid-1")
    assert "没有可用的 Emby 服务器" in result


def test_emby_registration_links_openid_and_enables_subscription(monkeypatch) -> None:
    """已使用的公众号邀请会关联 OpenID 与 Emby 用户，删除用户后收回权限。"""
    import app.plugins.wechatsubscribe as plugin_module

    user_batches = [
        [
            {"id": 5, "username": "alice", "server": "Emby",
             "server_type": "emby", "email": "alice@example.com",
             "expires": None, "created_at": ""},
        ],
        [],
    ]
    invitations = [
        {
            "id": 1,
            "label": "公众号 openid-new",
            "status": "used",
            "used_by": "alice",
            "server_names": ["Emby"],
        }
    ]

    class _WizarrLinkHttp:
        """模拟 Wizarr 用户列表与邀请列表。"""

        def __init__(self, **kwargs: Any) -> None:
            pass

        def get_res(self, url: str) -> _FakeResponse:
            if url.endswith("/api/invitations"):
                return _FakeResponse({"invitations": invitations})
            if url.endswith("/api/users"):
                return _FakeResponse({"users": user_batches.pop(0)})
            raise AssertionError(url)

    monkeypatch.setattr(plugin_module, "RequestUtils", _WizarrLinkHttp)
    plugin = _make_plugin(
        openids=("admin-openid",),
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_notify=False,
        emby_auto_authorize=True,
    )
    store: Dict[str, Any] = {}
    monkeypatch.setattr(plugin, "get_data", lambda key: store.get(key))
    monkeypatch.setattr(
        plugin, "save_data", lambda key, value: store.__setitem__(key, value)
    )

    assert plugin._is_allowed("openid-new") is False
    plugin.poll_emby_registrations()
    identities = store["emby_identities"]
    assert identities["openid-new"]["username"] == "alice"
    assert identities["openid-new"]["wizarr_user_id"] == "5"
    assert identities["openid-new"]["server"] == "Emby"
    assert plugin._is_allowed("openid-new") is True

    # Wizarr 中删除该用户后，下次轮询自动收回订阅权限
    plugin.poll_emby_registrations()
    assert "openid-new" not in store.get("emby_identities", {})
    assert plugin._is_allowed("openid-new") is False


def test_emby_code_mapping_links_without_label(monkeypatch) -> None:
    """Wizarr 未保存 label 时，通过本地邀请码映射仍能关联 OpenID。"""
    import app.plugins.wechatsubscribe as plugin_module

    users = [
        {"id": 5, "username": "alice", "server": "Emby",
         "server_type": "emby", "email": "", "expires": None,
         "created_at": ""},
    ]
    invitations = [
        {
            "id": 1,
            "url": "/j/ABC123",
            "label": None,
            "status": "used",
            "used_by": "alice",
            "server_names": ["Emby"],
        }
    ]

    class _WizarrCodeHttp:
        """模拟 Wizarr 用户与邀请列表接口。"""

        def __init__(self, **kwargs: Any) -> None:
            pass

        def get_res(self, url: str) -> _FakeResponse:
            if url.endswith("/api/invitations"):
                return _FakeResponse({"invitations": invitations})
            if url.endswith("/api/users"):
                return _FakeResponse({"users": users})
            raise AssertionError(url)

    monkeypatch.setattr(plugin_module, "RequestUtils", _WizarrCodeHttp)
    plugin = _make_plugin(
        openids=("admin-openid",),
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_notify=False,
        emby_auto_authorize=True,
    )
    store: Dict[str, Any] = {
        "emby_invitation_codes": {
            "ABC123": {"openid": "openid-new", "created_at": int(time.time())}
        }
    }
    monkeypatch.setattr(plugin, "get_data", lambda key: store.get(key))
    monkeypatch.setattr(
        plugin, "save_data", lambda key, value: store.__setitem__(key, value)
    )

    assert plugin._is_allowed("openid-new") is False
    plugin.poll_emby_registrations()
    assert store["emby_identities"]["openid-new"]["username"] == "alice"
    assert "ABC123" not in store["emby_invitation_codes"]
    assert plugin._is_allowed("openid-new") is True


def test_emby_used_by_user_object_matches_by_id(monkeypatch) -> None:
    """Wizarr 返回 used_by="<User 16>" 时按用户 ID 匹配并保留关联。"""
    import app.plugins.wechatsubscribe as plugin_module

    users = [
        {"id": 16, "username": "test", "server": "aBER Emby",
         "server_type": "emby", "email": "", "expires": None,
         "created_at": ""},
    ]
    invitations = [
        {
            "id": 3,
            "code": "KAS8DD1A0B",
            "label": None,
            "status": "used",
            "used_by": "<User 16>",
            "server_names": ["aBER Emby"],
        }
    ]

    class _WizarrReprHttp:
        """模拟新版 Wizarr 返回对象字符串的邀请列表。"""

        def __init__(self, **kwargs: Any) -> None:
            pass

        def get_res(self, url: str) -> _FakeResponse:
            if url.endswith("/api/invitations"):
                return _FakeResponse({"invitations": invitations})
            if url.endswith("/api/users"):
                return _FakeResponse({"users": users})
            raise AssertionError(url)

    monkeypatch.setattr(plugin_module, "RequestUtils", _WizarrReprHttp)
    plugin = _make_plugin(
        openids=("admin-openid",),
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
        emby_notify=False,
        emby_auto_authorize=True,
    )
    store: Dict[str, Any] = {
        "emby_invitation_codes": {
            "KAS8DD1A0B": {"openid": "openid-new", "created_at": int(time.time())}
        }
    }
    monkeypatch.setattr(plugin, "get_data", lambda key: store.get(key))
    monkeypatch.setattr(
        plugin, "save_data", lambda key, value: store.__setitem__(key, value)
    )

    plugin.poll_emby_registrations()
    entry = store["emby_identities"]["openid-new"]
    assert entry["username"] == "test"
    assert entry["wizarr_user_id"] == "16"
    assert plugin._is_allowed("openid-new") is True

    # 下一次轮询不应再误判用户消失并收回权限
    plugin.poll_emby_registrations()
    assert store["emby_identities"]["openid-new"]["username"] == "test"
    assert plugin._is_allowed("openid-new") is True


def test_unlisted_user_triggers_link_sync_before_search(monkeypatch) -> None:
    """已注册但尚未轮询同步的 OpenID 发送片名时会立即同步并继续搜索。"""
    plugin = _make_plugin(
        openids=("openid-1",),
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
    )

    def fake_poll() -> None:
        plugin._emby_linked_openids = {"stranger"}

    monkeypatch.setattr(plugin, "poll_emby_registrations", fake_poll)
    monkeypatch.setattr(
        plugin,
        "_search_and_subscribe",
        lambda openid, title, season: f"search:{openid}:{title}:{season}",
    )
    dispatched = plugin._dispatch_message(
        _message("搜 三体 第二季", openid="stranger", msg_id="u1")
    )
    assert "job" in dispatched
    assert dispatched["job"]() == "search:stranger:三体:2"


def test_unlisted_user_still_denied_without_emby_link(monkeypatch) -> None:
    """未关联有效 Emby 账号的非白名单用户同步后仍无结果，静默忽略。"""
    plugin = _make_plugin(
        openids=("openid-1",),
        wizarr_url="http://wizarr:5690",
        wizarr_api_key="wiz-key",
    )
    monkeypatch.setattr(plugin, "poll_emby_registrations", lambda: None)
    dispatched = plugin._dispatch_message(
        _message("搜 三体", openid="stranger", msg_id="u2")
    )
    assert "job" in dispatched
    assert dispatched["job"]() == ""


class _PortalRequest:
    """模拟门户接口的 FastAPI Request。"""

    def __init__(
        self,
        method: str = "GET",
        *,
        body: Any = None,
        headers: Dict[str, str] | None = None,
        query: Dict[str, str] | None = None,
        client_host: str = "127.0.0.1",
    ) -> None:
        self.method = method
        self._json = body if body is not None else {}
        self.headers = headers or {}
        self.query_params = query or {}
        self.client = SimpleNamespace(host=client_host)

    async def json(self) -> Any:
        return self._json


def _portal_plugin(monkeypatch, *, identities: Dict[str, Any] | None = None) -> tuple[WechatSubscribe, Dict[str, Any]]:
    """构造带门户关联数据的插件替身。"""
    plugin = _make_plugin(openids=("openid-1",), emby_notify=False)
    store: Dict[str, Any] = {
        "emby_identities": identities
        if identities is not None
        else {
            "openid-1": {
                "openid": "openid-1",
                "username": "alice",
                "server": "Emby",
                "wizarr_user_id": "1",
            }
        }
    }
    monkeypatch.setattr(plugin, "get_data", lambda key: store.get(key))
    monkeypatch.setattr(
        plugin, "save_data", lambda key, value: store.__setitem__(key, value)
    )
    return plugin, store


def _portal_token(plugin: WechatSubscribe, openid: str = "openid-1") -> str:
    """通过绑定码流程生成门户会话 Token。"""
    code = plugin._issue_portal_bind_code(openid)
    response = asyncio.run(
        plugin.api_portal_login(_PortalRequest("POST", body={"code": code}))
    )
    payload = json.loads(response.body)
    assert payload["success"] is True
    return payload["data"]["token"]


def test_portal_bind_command_generates_six_digit_code(monkeypatch) -> None:
    """已关联 Emby 的用户发送 /绑定 获得 6 位一次性绑定码。"""
    plugin, _store = _portal_plugin(monkeypatch)
    dispatched = plugin._dispatch_message(_message("/绑定", msg_id="bind-1"))
    reply = dispatched["reply"]
    assert "Emby 门户登录绑定码" in reply
    match = re.search(r"\d{6}", reply)
    assert match is not None
    assert "5 分钟内有效" in reply

    stranger = plugin._dispatch_message(
        _message("/绑定", openid="stranger", msg_id="bind-2")
    )
    assert stranger == {"silent": True}


def test_portal_bind_command_allows_whitelist_without_emby_identity(monkeypatch) -> None:
    """白名单账号即使未关联 Emby 也可以生成门户绑定码并登录。"""
    plugin, _store = _portal_plugin(monkeypatch, identities={})
    dispatched = plugin._dispatch_message(_message("/绑定", msg_id="bind-3"))
    reply = dispatched["reply"]
    assert "Emby 门户登录绑定码" in reply
    match = re.search(r"\d{6}", reply)
    assert match is not None
    code = match.group(0)
    response = asyncio.run(
        plugin.api_portal_login(_PortalRequest("POST", body={"code": code}))
    )
    assert response.status_code == 200
    payload = json.loads(response.body)
    assert payload["data"]["user"] == {"username": "已授权用户", "server": ""}
    token = payload["data"]["token"]
    me = asyncio.run(
        plugin.api_portal_me(
            _PortalRequest("GET", headers={"authorization": f"Bearer {token}"})
        )
    )
    assert me.status_code == 200
    assert json.loads(me.body)["data"]["username"] == "已授权用户"


def test_portal_login_session_and_logout(monkeypatch) -> None:
    """绑定码只能消费一次，登录后可访问 me 并退出。"""
    plugin, _store = _portal_plugin(monkeypatch)
    code = plugin._issue_portal_bind_code("openid-1")
    response = asyncio.run(
        plugin.api_portal_login(_PortalRequest("POST", body={"code": code}))
    )
    assert response.status_code == 200
    payload = json.loads(response.body)
    assert payload["data"]["user"] == {
        "username": "alice",
        "server": "Emby",
        "emby_bound": True,
        "emby_source": "wizarr",
        "can_unbind_emby": True,
    }
    token = payload["data"]["token"]
    headers = {"authorization": f"Bearer {token}"}

    reused = asyncio.run(
        plugin.api_portal_login(_PortalRequest("POST", body={"code": code}))
    )
    assert reused.status_code == 401

    me = asyncio.run(
        plugin.api_portal_me(_PortalRequest("GET", headers=headers))
    )
    assert me.status_code == 200
    assert json.loads(me.body)["data"]["username"] == "alice"

    logout = asyncio.run(
        plugin.api_portal_logout(_PortalRequest("POST", headers=headers))
    )
    assert logout.status_code == 200
    after = asyncio.run(
        plugin.api_portal_me(_PortalRequest("GET", headers=headers))
    )
    assert after.status_code == 401


def test_portal_session_revoked_when_emby_identity_removed(monkeypatch) -> None:
    """非白名单用户被收回 Emby 关联后，已有门户会话立即失效。"""
    plugin, store = _portal_plugin(monkeypatch)
    plugin._openids = set()
    token = _portal_token(plugin)
    store["emby_identities"] = {}
    response = asyncio.run(
        plugin.api_portal_me(
            _PortalRequest("GET", headers={"authorization": f"Bearer {token}"})
        )
    )
    assert response.status_code == 401


def _mini_portal(monkeypatch):
    """仅替换微信服务端；从插件路由进入实际绑定、登录和会话校验。"""
    import app.plugins.wechatsubscribe as module

    plugin, store = _portal_plugin(monkeypatch, identities={})
    plugin._mini_appid = "wx-test"
    plugin._mini_appsecret = "mini-secret"
    plugin._appid = "official"
    plugin._appsecret = "official-secret"
    plugin._wechat_proxy = "http://proxy:7890"
    responses = {
        "first": "mini-a", "again": "mini-a", "other": "mini-b",
        "invalid": None, "broken": "", "offline": "unavailable",
    }
    exchanges = []

    class Wechat:
        def __init__(self, **kwargs):
            assert kwargs["verify"] and kwargs["proxies"]["https"] == "http://proxy:7890"

        def get_res(self, url, *, params, allow_redirects):
            assert url == "https://api.weixin.qq.com/sns/jscode2session"
            assert not allow_redirects
            assert params["appid"] == "wx-test" and params["secret"] == "mini-secret"
            assert params["grant_type"] == "authorization_code"
            exchanges.append(params["js_code"])
            value = responses[params["js_code"]]
            if value == "unavailable":
                raise OSError("mini-secret")
            result = {"openid": value, "session_key": "never-store-this"}
            if value is None:
                result = {"errcode": 40029, "errmsg": "mini-secret"}
            return SimpleNamespace(status_code=200, json=lambda: result)

    monkeypatch.setattr(module, "RequestUtils", Wechat)
    routes = {route["path"]: route["endpoint"] for route in plugin.get_api()}

    def call(path, body=None, token=""):
        request = _PortalRequest("POST", body=body, headers={"Authorization": f"Bearer {token}"})
        response = asyncio.run(routes["/portal/api/" + path](request))
        assert b"mini-secret" not in response.body and b"never-store-this" not in response.body
        return response.status_code, json.loads(response.body)

    return plugin, store, exchanges, call


def test_portal_wechat_first_bind_login_unlink(monkeypatch):
    plugin, store, exchanges, call = _mini_portal(monkeypatch)
    assert call("wechat/login", {"js_code": "first", "openid": "openid-1"})[0] == 403
    code = plugin._issue_portal_bind_code("openid-1")
    status, result = call("wechat/login", {"js_code": "first", "code": code})
    assert status == 200 and result["data"]["user"]["wechat_linked"] is True
    token = result["data"]["token"]
    assert call("login", {"code": code})[0] == 401
    assert call("logout", token=token)[0] == 200
    assert call("me", token=token)[0] == 401
    status, again = call("wechat/login", {"js_code": "again"})
    assert status == 200 and again["data"]["token"] != token
    token = again["data"]["token"]
    assert call("me", token=token)[1]["data"]["wechat_linked"] is True
    assert "never-store-this" not in str(store) and "mini-a" not in str(store)
    assert exchanges == ["first", "first", "again"]
    assert call("wechat/unlink")[0] == 401
    assert call("wechat/unlink", token=token)[0] == 200
    assert call("me", token=token)[0] == 401
    assert call("wechat/login", {"js_code": "again"})[0] == 403
    assert call("me", token=_portal_token(plugin))[0] == 200


def test_portal_wechat_errors_preserve_code_and_fallback(monkeypatch):
    plugin, _, exchanges, call = _mini_portal(monkeypatch)
    code = plugin._issue_portal_bind_code("openid-1")
    assert call("wechat/login", {"openid": "openid-1", "code": code})[0] == 400
    for js_code in ("invalid", "broken", "offline"):
        assert call("wechat/login", {"js_code": js_code, "code": code})[0] >= 400
    plugin._mini_appsecret = ""
    assert call("wechat/login", {"js_code": "first", "code": code})[0] == 503
    assert exchanges == ["invalid", "broken", "offline"]
    assert call("login", {"code": code})[0] == 200


def test_portal_wechat_no_reassignment_or_stale_authorization(monkeypatch):
    plugin, _, _, call = _mini_portal(monkeypatch)
    plugin._openids.add("openid-2")
    def link(user, js):
        return call("wechat/login", {"js_code": js, "code": plugin._issue_portal_bind_code(user)})
    status, result = link("openid-1", "first")
    assert status == 200
    assert link("openid-2", "again")[0] == 409
    assert link("openid-1", "other")[0] == 409
    assert call("wechat/login", {"js_code": "other"})[0] == 403
    plugin._openids.remove("openid-1")
    assert call("wechat/login", {"js_code": "again"})[0] == 403
    assert call("me", token=result["data"]["token"])[0] == 401


def test_portal_wechat_official_unlink_and_disabled_auto_auth(monkeypatch):
    plugin, store, _, call = _mini_portal(monkeypatch)
    store["emby_identities"] = {"openid-1": {"username": "alice"}}
    plugin._openids.clear()
    def bind():
        code = plugin._issue_portal_bind_code("openid-1")
        return call("wechat/login", {"js_code": "first", "code": code})[1]["data"]["token"]
    token = bind()
    assert plugin._dispatch_message(_message("/解绑小程序", openid="unknown")) == {"silent": True}
    assert call("me", token=token)[0] == 200
    plugin._dispatch_message(_message("/解绑小程序", msg_id="unlink"))
    assert call("me", token=token)[0] == 401
    assert call("wechat/login", {"js_code": "again"})[0] == 403


def test_portal_media_calendar_monthly_and_episodes(monkeypatch) -> None:
    """放送日历按月返回完整月历日期、整型 day_num、分集精确播出日与个人已订标记。"""
    import calendar as _calendar
    from datetime import date as _date
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _ = _portal_plugin(monkeypatch)
    target_year = _date.today().year
    target_month = 5
    ym = f"{target_year:04d}-{target_month:02d}"
    first_wd_0, days_in_month = _calendar.monthrange(target_year, target_month)

    plugin._record_user_subscription(
        "openid-1",
        {
            "type": "电视剧",
            "media_source": "tmdb",
            "media_id": "209867",
            "title": "葬送的芙莉莲",
        },
        season=1,
    )
    sub_obj = SimpleNamespace(
        id=1,
        name="葬送的芙莉莲",
        year="2023",
        type="电视剧",
        tmdbid=209867,
        doubanid=None,
        media_source="tmdb",
        media_id="209867",
        season=1,
        poster="/frieren.jpg",
        backdrop=None,
        description="勇者一行人。",
        vote=8.9,
        state="R",
        last_update=f"{ym}-01",
        date=f"{ym}-01",
        total_episode=28,
        lack_episode=2,
    )

    class _FakeMediaChain:
        def tmdb_episodes(self, tmdbid, season):
            assert tmdbid == 209867 and season == 1
            return [
                SimpleNamespace(episode_number=8, air_date=f"{ym}-02"),
                SimpleNamespace(episode_number=9, air_date=f"{ym}-09"),
            ]

    class _FakeRecommendChain:
        def bangumi_calendar(self, page=1, count=50):
            return []

        def tmdb_tvs(self, sort_by="popularity.desc", page=1):
            return [
                {
                    "title": "假面骑士",
                    "year": "1971",
                    "type": "电视剧",
                    "tmdb_id": 2661,
                    "first_air_date": "1971-04-03",
                    "vote_average": 6.5,
                },
                {
                    "title": "无限挑战",
                    "year": "2005",
                    "type": "电视剧",
                    "tmdb_id": 4832,
                    "first_air_date": "2005-04-23",
                    "vote_average": 7.6,
                },
            ]

        def tmdb_movies(self, sort_by="popularity.desc", page=1):
            return [
                {
                    "title": "五月大片",
                    "year": str(target_year),
                    "type": "电影",
                    "tmdb_id": 999001,
                    "release_date": f"{ym}-15",
                    "vote_average": 8.4,
                }
            ]

        def douban_movie_showing(self, page=1, count=30):
            return []

        def douban_tv_hot(self, page=1, count=30):
            return []

        def douban_tvs(self, sort="R", tags="", page=1, count=30):
            return []

    monkeypatch.setattr(
        plugin_module,
        "list_subscriptions",
        lambda **kwargs: SimpleNamespace(items=[sub_obj], total=1),
    )
    monkeypatch.setattr(plugin_module, "MediaChain", _FakeMediaChain)
    monkeypatch.setattr(plugin_module, "RecommendChain", _FakeRecommendChain)

    token = _portal_token(plugin)
    response = asyncio.run(
        plugin.api_portal_media_calendar(
            _PortalRequest(
                "GET",
                query={"month": ym},
                headers={"authorization": f"Bearer {token}"},
            )
        )
    )
    assert response.status_code == 200
    data = json.loads(response.body)["data"]
    assert data["month"] == ym
    assert data["month_label"] == f"{target_year}年{target_month}月"
    assert data["year"] == target_year
    assert data["month_num"] == target_month
    assert data["first_weekday"] == first_wd_0 + 1
    assert data["days_in_month"] == days_in_month
    assert len(data["month_days"]) == days_in_month
    assert all(isinstance(d["day_num"], int) for d in data["month_days"])

    day2 = next(d for d in data["month_days"] if d["date"] == f"{ym}-02")
    assert day2["short_date"] == "05-02"
    assert len(day2["items"]) == 1
    assert day2["items"][0]["title"] == "葬送的芙莉莲"
    assert day2["items"][0]["episode_label"] == "S1E08"
    assert day2["items"][0]["my_subscribed"] is True

    day15 = next(d for d in data["month_days"] if d["date"] == f"{ym}-15")
    assert any(it["title"] == "五月大片" for it in day15["items"])
    all_titles = {
        it["title"]
        for d in (data["month_days"] + data["days"])
        for it in d["items"]
    }
    assert "假面骑士" not in all_titles
    assert "无限挑战" not in all_titles


def test_portal_media_calendar_v3_tmdb_chain_movies_and_paginated_bangumi(monkeypatch) -> None:
    """兼容 V3 MediaChain(无 tmdb_episodes) + TmdbChain、同日多集合并、已订电影上映日与 Bangumi 全周分页。"""
    import sys
    import types
    from datetime import date as _date
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _ = _portal_plugin(monkeypatch)
    today = _date.today()
    ym = f"{today.year:04d}-{today.month:02d}"

    sub_tv = SimpleNamespace(
        id=101,
        name="士兵荣耀",
        year=str(today.year),
        type="电视剧",
        season=1,
        tmdbid=900101,
        poster="",
        backdrop="",
        vote=8.6,
        description="双集连播测试",
        state="R",
    )
    sub_movie = SimpleNamespace(
        id=102,
        name="偷偷藏不住",
        year=str(today.year),
        type="电影",
        tmdbid=900102,
        poster="",
        backdrop="",
        vote=8.1,
        description="已订阅电影",
        state="R",
    )

    # 模拟 MoviePilot V3 真实 MediaChain：没有 tmdb_episodes，但支持 tmdb_info
    class _V3MediaChain:
        def tmdb_info(self, tmdbid=None, mtype=None, season=None):
            if tmdbid == 900102:
                return {"id": 900102, "release_date": f"{ym}-03"}
            return {}

    class _FakeTmdbChain:
        def tmdb_episodes(self, tmdbid=None, season=None):
            if tmdbid == 900101 and season == 1:
                return [
                    SimpleNamespace(episode_number=11, air_date=f"{ym}-02"),
                    SimpleNamespace(episode_number=12, air_date=f"{ym}-02"),
                ]
            return []

    fake_tmdb_mod = types.ModuleType("app.chain.tmdb")
    fake_tmdb_mod.TmdbChain = _FakeTmdbChain
    monkeypatch.setitem(sys.modules, "app.chain.tmdb", fake_tmdb_mod)

    bangumi_pages_called: List[Tuple[int, int]] = []

    class _PaginatedRecommendChain:
        def bangumi_calendar(self, page=1, count=30):
            bangumi_pages_called.append((page, count))
            if page == 1:
                # 填满第 1 页（50 条，全部周一~周三），触发继续拉取第 2 页
                return [
                    {
                        "title": f"周{(i % 3) + 1}番{i}",
                        "year": str(today.year),
                        "type": "电视剧",
                        "media_source": "bangumi",
                        "media_id": str(5000 + i),
                        "air_weekday": (i % 3) + 1,
                    }
                    for i in range(count)
                ]
            if page == 2:
                # 第 2 页包含周四~周日番剧，且数量 < count 表示末页
                return [
                    {
                        "title": f"周{wd}新番",
                        "year": str(today.year),
                        "type": "电视剧",
                        "media_source": "bangumi",
                        "media_id": str(6000 + wd),
                        "air_weekday": wd,
                    }
                    for wd in (4, 5, 6, 7)
                ]
            return []

    monkeypatch.setattr(
        plugin_module,
        "list_subscriptions",
        lambda **kwargs: SimpleNamespace(items=[sub_tv, sub_movie], total=2),
    )
    monkeypatch.setattr(
        plugin_module,
        "list_subscription_history",
        lambda **kwargs: SimpleNamespace(items=[], total=0),
    )
    monkeypatch.setattr(plugin_module, "MediaChain", _V3MediaChain)
    monkeypatch.setattr(plugin_module, "RecommendChain", _PaginatedRecommendChain)

    token = _portal_token(plugin)
    response = asyncio.run(
        plugin.api_portal_media_calendar(
            _PortalRequest(
                "GET",
                query={"month": ym},
                headers={"authorization": f"Bearer {token}"},
            )
        )
    )
    assert response.status_code == 200
    data = json.loads(response.body)["data"]

    # 1) TmdbChain 分集生效且同日两集合并为 S1E11-E12
    day2 = next(d for d in data["month_days"] if d["date"] == f"{ym}-02")
    soldiers = next((it for it in day2["items"] if it["title"] == "士兵荣耀"), None)
    assert soldiers is not None
    assert soldiers["episode_label"] == "S1E11-E12"
    assert soldiers["subscribed"] is True

    # 2) 已订阅电影上映日精确落格
    day3 = next(d for d in data["month_days"] if d["date"] == f"{ym}-03")
    movie_it = next((it for it in day3["items"] if it["title"] == "偷偷藏不住"), None)
    assert movie_it is not None
    assert movie_it["type"] == "电影"
    assert movie_it["subscribed"] is True

    # 3) Bangumi 每日放送分页拉取第 1 页与第 2 页，周四~周日均不再为空
    assert len(bangumi_pages_called) == 2
    weekdays_with_bangumi = {
        d["weekday"]
        for d in data["month_days"]
        if any(it.get("media_source") == "bangumi" for it in d["items"])
    }
    assert weekdays_with_bangumi == {1, 2, 3, 4, 5, 6, 7}


def test_portal_media_calendar_v3_themoviedb_episode_group_douban_and_digital_movie(
    monkeypatch,
) -> None:
    """回归：MoviePilot V3 真实 SubscriptionSnapshot 仅有 media_source=themoviedb + media_id（无旧 tmdbid），
    且需透传 episode_group、反查豆瓣订阅、提取电影数字发行日（type=4）及跨月当周排期。"""
    import sys
    import types
    from datetime import date as _date, timedelta as _timedelta
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _ = _portal_plugin(monkeypatch)
    today = _date.today()
    ym = f"{today.year:04d}-{today.month:02d}"
    monday = today - _timedelta(days=today.isoweekday() - 1)
    # 故意构造 4 条纯 V3 风格订阅（全部不含旧 tmdbid / tmdb_id 字段）
    sub_v3_tv = SimpleNamespace(
        id=201,
        name="凡人修仙传",
        year="2020",
        type="电视剧",
        season=1,
        media_source=MediaSource.TMDB,
        media_id="106449",
        episode_group="65a0group001",
        poster="",
        backdrop="",
        vote=8.8,
        description="使用 TMDB 剧集组的长篇番剧",
        state="R",
    )
    sub_douban_tv = SimpleNamespace(
        id=202,
        name="喜人奇妙夜",
        year=str(today.year),
        type="电视剧",
        season=1,
        media_source=MediaSource.Douban,
        media_id="36888001",
        episode_group=None,
        poster="",
        backdrop="",
        vote=8.5,
        description="豆瓣来源订阅",
        state="R",
    )
    sub_v3_movie = SimpleNamespace(
        id=203,
        name="偷偷藏不住",
        year=str(today.year),
        type="电影",
        media_source=MediaSource.TMDB,
        media_id="998877",
        poster="",
        backdrop="",
        vote=7.9,
        description="仅数字发行日落在当月的电影",
        state="R",
    )

    tmdb_ep_calls: List[Tuple[int, int, Any]] = []

    class _V3RealMediaChain:
        def recognize_media(
            self,
            media_source=None,
            media_id=None,
            mtype=None,
            episode_group=None,
            **kwargs,
        ):
            if media_source == MediaSource.Douban and media_id == "36888001":
                return SimpleNamespace(tmdb_id=255001)
            if media_source == MediaSource.TMDB and media_id == "998877":
                return SimpleNamespace(
                    tmdb_id=998877,
                    release_date="2025-05-01",
                    release_dates=[
                        {"type": 3, "date": "2025-05-01T00:00:00.000Z"},
                        {"type": 4, "date": f"{ym}-03T00:00:00.000Z"},
                        {"type": 4, "date": f"{ym}-15T00:00:00.000Z"},
                    ],
                )
            return None

    class _V3RealTmdbChain:
        def tmdb_episodes(self, tmdbid=None, season=None, episode_group=None):
            tmdb_ep_calls.append((tmdbid, season, episode_group))
            if tmdbid == 106449 and season == 1 and episode_group == "65a0group001":
                return [
                    SimpleNamespace(episode_number=207, air_date=f"{ym}-02"),
                    SimpleNamespace(episode_number=206, air_date=monday.strftime("%Y-%m-%d")),
                ]
            if tmdbid == 255001 and season == 1:
                return [
                    SimpleNamespace(episode_number=8, air_date=f"{ym}-02"),
                ]
            return []

    fake_tmdb_mod = types.ModuleType("app.chain.tmdb")
    fake_tmdb_mod.TmdbChain = _V3RealTmdbChain
    monkeypatch.setitem(sys.modules, "app.chain.tmdb", fake_tmdb_mod)

    class _EmptyRecommendChain:
        def bangumi_calendar(self, page=1, count=50):
            return []

    monkeypatch.setattr(
        plugin_module,
        "list_subscriptions",
        lambda **kwargs: SimpleNamespace(
            items=[sub_v3_tv, sub_douban_tv, sub_v3_movie], total=3
        ),
    )
    monkeypatch.setattr(
        plugin_module,
        "list_subscription_history",
        lambda **kwargs: SimpleNamespace(items=[], total=0),
    )
    monkeypatch.setattr(plugin_module, "MediaChain", _V3RealMediaChain)
    monkeypatch.setattr(plugin_module, "RecommendChain", _EmptyRecommendChain)

    token = _portal_token(plugin)
    response = asyncio.run(
        plugin.api_portal_media_calendar(
            _PortalRequest(
                "GET",
                query={"month": ym},
                headers={"authorization": f"Bearer {token}"},
            )
        )
    )
    assert response.status_code == 200
    data = json.loads(response.body)["data"]

    day2 = next(d for d in data["month_days"] if d["date"] == f"{ym}-02")
    titles_day2 = {it["title"]: it for it in day2["items"]}
    # 1) media_source=themoviedb 且带 episode_group 的订阅命中当天
    assert "凡人修仙传" in titles_day2
    assert titles_day2["凡人修仙传"]["episode_label"] == "S1E207"
    assert titles_day2["凡人修仙传"]["media_source"] == MediaSource.TMDB.value
    assert (106449, 1, "65a0group001") in tmdb_ep_calls
    # 2) 豆瓣来源订阅通过 recognize_media 反查 TMDB ID 后命中当天
    assert "喜人奇妙夜" in titles_day2
    assert titles_day2["喜人奇妙夜"]["episode_label"] == "S1E08"
    # 3) 电影取最早数字发行日（type=4 -> 3 号，而非院线 2025-05-01 或更晚的 15 号）
    day3 = next(d for d in data["month_days"] if d["date"] == f"{ym}-03")
    assert any(it["title"] == "偷偷藏不住" and it["type"] == "电影" for it in day3["items"])
    # 4) 当周周一（即便跨月）也应出现在 days[0]
    monday_bucket = next(d for d in data["days"] if d["date"] == monday.strftime("%Y-%m-%d"))
    assert any(it["title"] == "凡人修仙传" for it in monday_bucket["items"])

def test_portal_trending_localizes_foreign_titles_to_chinese(monkeypatch) -> None:
    """热门列表遇到外文标题时自动补全中文译名并缓存复用。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _ = _portal_plugin(monkeypatch)
    recognize_calls: List[Any] = []

    class _FakeRecommend:
        def tmdb_trending(self, page=1):
            return [
                {
                    "title": "En nombre de",
                    "year": "2026",
                    "type": "电影",
                    "tmdb_id": 777001,
                    "vote_average": 7.8,
                },
                {
                    "title": "葬送的芙莉莲",
                    "year": "2023",
                    "type": "电视剧",
                    "tmdb_id": 209867,
                    "vote_average": 8.9,
                },
            ]

    class _FakeMedia:
        def recognize_media(self, **kwargs):
            recognize_calls.append(kwargs)
            return SimpleNamespace(title="以他之名", overview="中文剧情简介")

    monkeypatch.setattr(plugin_module, "RecommendChain", _FakeRecommend)
    monkeypatch.setattr(plugin_module, "MediaChain", _FakeMedia)

    items1 = plugin._fetch_portal_trending("all", 1)
    assert items1[0]["title"] == "以他之名"
    assert items1[0]["overview"] == "中文剧情简介"
    assert items1[1]["title"] == "葬送的芙莉莲"
    assert len(recognize_calls) == 1

    # 第二次命中 24h 中文标题缓存，不再重复调用 recognize_media
    items2 = plugin._fetch_portal_trending("all", 1)
    assert items2[0]["title"] == "以他之名"
    assert len(recognize_calls) == 1
    token = bind()
    plugin._emby_auto_authorize = False
    assert call("me", token=token)[0] == 401
    assert call("wechat/login", {"js_code": "again"})[0] == 403


def test_portal_subscriptions_maps_snapshot(monkeypatch) -> None:
    """订阅列表接口返回快照字段并将海报转换为图片代理地址。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)
    token = _portal_token(plugin)
    snapshot = SimpleNamespace(
        model_dump=lambda: {
            "id": 7,
            "name": "三体",
            "year": "2023",
            "type": "电视剧",
            "season": 1,
            "poster": "https://image.tmdb.org/t/p/w500/a.jpg",
            "backdrop": None,
            "vote": 8.7,
            "description": "科幻",
            "state": "订阅中",
            "last_update": "2026-12-30",
            "date": "2026-12-29",
            "total_episode": 30,
            "lack_episode": 2,
            "media_source": "themoviedb",
            "media_id": "100",
        }
    )
    result = SimpleNamespace(items=[snapshot], total=1)
    monkeypatch.setattr(
        plugin_module, "list_subscriptions", lambda **kwargs: result
    )
    response = asyncio.run(
        plugin.api_portal_subscriptions(
            _PortalRequest(
                "GET", headers={"authorization": f"Bearer {token}"}
            )
        )
    )
    assert response.status_code == 200
    data = json.loads(response.body)["data"]
    assert data["total"] == 1
    item = data["items"][0]
    assert item["name"] == "三体"
    assert item["type"] == "电视剧"
    assert item["lack_episode"] == 2
    assert item["poster"].startswith(
        "/api/v1/plugin/WechatSubscribe/portal/image?u="
    )


def test_portal_subscription_history(monkeypatch) -> None:
    """已入库订阅历史接口返回已完成订阅快照并按 date 倒序请求。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)
    token = _portal_token(plugin)
    snapshot = SimpleNamespace(
        id=99,
        name="沙丘2",
        year="2024",
        type=MediaType.MOVIE,
        season=None,
        poster="https://image.tmdb.org/t/p/w500/dune2.jpg",
        backdrop="https://image.tmdb.org/t/p/w780/dune2-bg.jpg",
        vote=8.4,
        description="保罗在厄拉科斯星球的命运之战",
        date="2026-04-12 20:30:00",
        total_episode=None,
        media_source=MediaSource.TMDB,
        media_id="693134",
    )
    captured: Dict[str, Any] = {}

    def fake_history(**kwargs):
        captured.update(kwargs)
        return SimpleNamespace(items=[snapshot], total=1)

    monkeypatch.setattr(plugin_module, "list_subscription_history", fake_history)
    response = asyncio.run(
        plugin.api_portal_subscription_history(
            _PortalRequest(
                "GET",
                headers={"authorization": f"Bearer {token}"},
                query={"page": "2", "count": "20"},
            )
        )
    )
    assert response.status_code == 200
    assert captured["page"]["page"] == 2
    assert captured["page"]["count"] == 20
    assert captured["page"]["sort"] == {"field": "date", "direction": "desc"}
    data = json.loads(response.body)["data"]
    assert data["total"] == 1
    item = data["items"][0]
    assert item["id"] == 99
    assert item["name"] == "沙丘2"
    assert item["type"] == "电影"
    assert item["state"] == "C"
    assert item["lack_episode"] == 0
    assert item["date"] == "2026-04-12 20:30:00"
    assert item["media_id"] == "693134"
    assert item["poster"].startswith(
        "/api/v1/plugin/WechatSubscribe/portal/image?u="
    )


def test_portal_media_search_and_subscribe(monkeypatch) -> None:
    """门户搜索返回候选，订阅接口调用订阅链并区分新增与已存在。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)
    token = _portal_token(plugin)
    headers = {"authorization": f"Bearer {token}"}

    class _Chain:
        def search_medias(self, meta: Any, media_source: Any) -> List[Any]:
            return [
                SimpleNamespace(
                    title="三体",
                    year="2023",
                    type=MediaType.TV,
                    media_source=MediaSource.TMDB,
                    media_id="100",
                    number_of_seasons=2,
                    poster_path="https://image.tmdb.org/t/p/original/a.jpg",
                    backdrop_path=None,
                    overview="科幻剧集",
                    vote_average=8.7,
                )
            ]

    calls: List[Dict[str, Any]] = []

    class _Subscriber:
        def add(self, **kwargs: Any) -> tuple:
            calls.append(kwargs)
            return (1, "新增订阅成功")

    monkeypatch.setattr(plugin_module, "MetaInfo", _MetaStub)
    monkeypatch.setattr(plugin_module, "MediaChain", lambda: _Chain())
    monkeypatch.setattr(plugin_module, "SubscribeChain", lambda: _Subscriber())

    search = asyncio.run(
        plugin.api_portal_media_search(
            _PortalRequest("POST", body={"keyword": "三体"}, headers=headers)
        )
    )
    assert search.status_code == 200
    candidate = json.loads(search.body)["data"]["items"][0]
    assert candidate["media_source"] == "themoviedb"
    assert candidate["poster"].startswith(
        "/api/v1/plugin/WechatSubscribe/portal/image?u="
    )

    subscribe = asyncio.run(
        plugin.api_portal_media_subscribe(
            _PortalRequest(
                "POST",
                body={
                    "title": "三体",
                    "year": "2023",
                    "type": "电视剧",
                    "media_source": "themoviedb",
                    "media_id": "100",
                    "season": 2,
                },
                headers=headers,
            )
        )
    )
    assert subscribe.status_code == 200
    data = json.loads(subscribe.body)["data"]
    assert data["added"] is True
    assert data["my_added"] is True
    assert calls[0]["season"] == 2
    assert calls[0]["mtype"] == MediaType.TV


def test_portal_user_subscriptions_isolation_and_join_existing(monkeypatch) -> None:
    """个人订阅关系表隔离用户视图，全站已有订阅（如自动榜单）可加入当前用户我的订阅，公众号同步计入。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, store = _portal_plugin(monkeypatch)
    store["emby_identities"] = {
        "openid-alice": {"username": "alice", "server": "Emby"},
        "openid-bob": {"username": "bob", "server": "Emby"},
    }
    token_alice = plugin._create_portal_session(
        "openid-alice", {"username": "alice", "server": "Emby"}
    )
    token_bob = plugin._create_portal_session(
        "openid-bob", {"username": "bob", "server": "Emby"}
    )

    # 模拟自动榜单已订阅「怪奇物语」(id=10, media_id=66732) 与 Bob 独有订阅「沙丘」(id=11, media_id=438631)
    mp_active = [
        SimpleNamespace(
            id=10,
            name="怪奇物语",
            year="2016",
            type=MediaType.TV,
            season=1,
            poster="https://image.tmdb.org/t/p/w500/st.jpg",
            backdrop=None,
            vote=8.6,
            description="自动榜单订阅",
            state="R",
            last_update="2026-12-30",
            date="2026-12-01",
            total_episode=8,
            lack_episode=1,
            media_source=MediaSource.TMDB,
            media_id="66732",
        ),
        SimpleNamespace(
            id=11,
            name="沙丘",
            year="2021",
            type=MediaType.MOVIE,
            season=None,
            poster="https://image.tmdb.org/t/p/w500/dune.jpg",
            backdrop=None,
            vote=8.0,
            description="电影",
            state="R",
            last_update="2026-12-30",
            date="2026-12-02",
            total_episode=None,
            lack_episode=None,
            media_source=MediaSource.TMDB,
            media_id="438631",
        ),
    ]
    mp_history = [
        SimpleNamespace(
            id=99,
            name="怪奇物语",
            year="2016",
            type=MediaType.TV,
            season=1,
            poster="https://image.tmdb.org/t/p/w500/st.jpg",
            backdrop=None,
            vote=8.6,
            description="自动榜单订阅",
            date="2026-12-31 12:00:00",
            total_episode=8,
            media_source=MediaSource.TMDB,
            media_id="66732",
        )
    ]

    monkeypatch.setattr(
        plugin_module,
        "list_subscriptions",
        lambda **kwargs: SimpleNamespace(items=mp_active, total=len(mp_active)),
    )
    monkeypatch.setattr(
        plugin_module,
        "list_subscription_history",
        lambda **kwargs: SimpleNamespace(items=mp_history, total=len(mp_history)),
    )

    class _ExistingSubscriber:
        def add(self, **kwargs: Any) -> tuple:
            if kwargs.get("media_id") == "66732":
                return (10, "订阅已存在")
            return (11, "新增订阅成功")

    monkeypatch.setattr(
        plugin_module, "SubscribeChain", lambda: _ExistingSubscriber()
    )

    # 1. Alice 初始我的订阅为空，全站可见 2 条且均标记 my_subscribed=False
    r_empty = asyncio.run(
        plugin.api_portal_subscriptions(
            _PortalRequest(
                "GET",
                headers={"authorization": f"Bearer {token_alice}"},
                query={"scope": "mine"},
            )
        )
    )
    assert json.loads(r_empty.body)["data"]["total"] == 0

    r_all = asyncio.run(
        plugin.api_portal_subscriptions(
            _PortalRequest(
                "GET",
                headers={"authorization": f"Bearer {token_alice}"},
                query={"scope": "all"},
            )
        )
    )
    all_data = json.loads(r_all.body)["data"]
    assert all_data["total"] == 2
    assert all(not item["my_subscribed"] for item in all_data["items"])

    # 2. Alice 订阅自动榜单已存在的「怪奇物语」-> 不重复建任务，但加入 Alice 个人订阅
    r_join = asyncio.run(
        plugin.api_portal_media_subscribe(
            _PortalRequest(
                "POST",
                headers={"authorization": f"Bearer {token_alice}"},
                body={
                    "title": "怪奇物语",
                    "year": "2016",
                    "type": "电视剧",
                    "media_source": "themoviedb",
                    "media_id": "66732",
                    "season": 1,
                },
            )
        )
    )
    join_data = json.loads(r_join.body)["data"]
    assert join_data["added"] is False
    assert join_data["exists"] is True
    assert join_data["my_added"] is True
    assert "已加入我的订阅" in join_data["message"]

    # 3. 再次点击则提示订阅已存在且 already_mine=True
    r_dup = asyncio.run(
        plugin.api_portal_media_subscribe(
            _PortalRequest(
                "POST",
                headers={"authorization": f"Bearer {token_alice}"},
                body={
                    "title": "怪奇物语",
                    "year": "2016",
                    "type": "电视剧",
                    "media_source": "themoviedb",
                    "media_id": "66732",
                    "season": 1,
                },
            )
        )
    )
    dup_data = json.loads(r_dup.body)["data"]
    assert dup_data["already_mine"] is True

    # 4. Bob 通过公众号文本添加「沙丘」-> 同步计入 Bob 个人订阅，不出现在 Alice 的我的订阅
    oa_msg = plugin._add_subscription(
        {
            "title": "沙丘",
            "year": "2021",
            "type": MediaType.MOVIE,
            "media_source": MediaSource.TMDB,
            "media_id": "438631",
        },
        None,
        openid="openid-bob",
        username="bob",
    )
    assert oa_msg.startswith("已添加订阅")

    r_alice_mine = asyncio.run(
        plugin.api_portal_subscriptions(
            _PortalRequest(
                "GET",
                headers={"authorization": f"Bearer {token_alice}"},
                query={"scope": "mine"},
            )
        )
    )
    alice_items = json.loads(r_alice_mine.body)["data"]["items"]
    assert [it["name"] for it in alice_items] == ["怪奇物语"]
    assert alice_items[0]["my_subscribed"] is True

    r_bob_mine = asyncio.run(
        plugin.api_portal_subscriptions(
            _PortalRequest(
                "GET",
                headers={"authorization": f"Bearer {token_bob}"},
                query={"scope": "mine"},
            )
        )
    )
    bob_items = json.loads(r_bob_mine.body)["data"]["items"]
    assert [it["name"] for it in bob_items] == ["沙丘"]

    # 5. 已入库历史同样按用户隔离：Alice 能看到怪奇物语，Bob 个人历史为空
    r_alice_hist = asyncio.run(
        plugin.api_portal_subscription_history(
            _PortalRequest(
                "GET",
                headers={"authorization": f"Bearer {token_alice}"},
                query={"scope": "mine"},
            )
        )
    )
    assert len(json.loads(r_alice_hist.body)["data"]["items"]) == 1

    r_bob_hist = asyncio.run(
        plugin.api_portal_subscription_history(
            _PortalRequest(
                "GET",
                headers={"authorization": f"Bearer {token_bob}"},
                query={"scope": "mine"},
            )
        )
    )
    assert json.loads(r_bob_hist.body)["data"]["total"] == 0


def test_portal_emby_libraries_and_items(monkeypatch) -> None:
    """门户媒体库接口读取 Emby 配置并转换媒体库和条目字段。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)
    token = _portal_token(plugin)
    headers = {"authorization": f"Bearer {token}"}

    class _Conf:
        def __init__(self, name: str, type_name: str, enabled: bool = True) -> None:
            self.name = name
            self.type = type_name
            self.enabled = enabled

    class _Helper:
        def get_configs(self) -> Dict[str, Any]:
            return {"Emby": _Conf("Emby", "emby")}

    class _Library:
        def model_dump(self) -> Dict[str, Any]:
            return {
                "id": "lib-1",
                "item_id": "lib-1",
                "name": "电影",
                "type": "电影",
                "item_count": 12,
                "image": "http://emby.local/lib.jpg",
            }

    class _BrowseItem:
        def model_dump(self) -> Dict[str, Any]:
            return {
                "item_id": "item-1",
                "title": "沙丘",
                "year": 2024,
                "media_type": "电影",
                "item_type": "Movie",
                "poster": "http://emby.local/poster.jpg",
                "overview": "沙漠星球",
            }

    class _Page:
        items = [_BrowseItem()]
        total_count = 1
        has_more = False
        next_start_index = None

    class _MediaServerChain:
        def librarys(self, server: str, **kwargs: Any) -> List[Any]:
            assert server == "Emby"
            return [_Library()]

        def browse_items(self, server: str, **kwargs: Any) -> Any:
            assert server == "Emby"
            assert kwargs["library_id"] == "lib-1"
            return _Page()

    monkeypatch.setattr(plugin_module, "MediaServerHelper", lambda: _Helper())
    monkeypatch.setattr(
        plugin_module, "MediaServerChain", lambda: _MediaServerChain()
    )

    libraries = asyncio.run(
        plugin.api_portal_emby_libraries(
            _PortalRequest("GET", headers=headers)
        )
    )
    assert libraries.status_code == 200
    server = json.loads(libraries.body)["data"]["servers"][0]
    assert server["name"] == "Emby"
    assert server["libraries"][0]["id"] == "lib-1"
    assert server["libraries"][0]["image"].startswith(
        "/api/v1/plugin/WechatSubscribe/portal/image?u="
    )

    items = asyncio.run(
        plugin.api_portal_emby_items(
            _PortalRequest(
                "GET",
                headers=headers,
                query={"server": "Emby", "library_id": "lib-1"},
            )
        )
    )
    assert items.status_code == 200
    data = json.loads(items.body)["data"]
    assert data["items"][0]["title"] == "沙丘"
    assert data["items"][0]["image"].startswith(
        "/api/v1/plugin/WechatSubscribe/portal/image?u="
    )


def test_portal_image_proxy_verifies_signature(monkeypatch) -> None:
    """图片代理只接受插件签名的地址，并返回上游图片内容。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)
    signed = plugin._portal_image_url("https://example.com/a.jpg")
    assert signed is not None
    parsed = urlparse(signed)
    query = {key: values[0] for key, values in parse_qs(parsed.query).items()}

    class _Response:
        status_code = 200
        headers = {"Content-Type": "image/jpeg"}
        content = b"jpeg-bytes"

    fetched: List[str] = []

    class _Http:
        def __init__(self, **kwargs: Any) -> None:
            self.kwargs = kwargs

        def get_res(self, url: str) -> _Response:
            fetched.append(url)
            return _Response()

    monkeypatch.setattr(plugin_module, "RequestUtils", _Http)

    class _Request:
        def __init__(self, params: Dict[str, str]) -> None:
            self.query_params = params

    response = plugin.api_portal_image(_Request(query))
    assert response.status_code == 200
    assert response.body == b"jpeg-bytes"
    assert fetched == ["https://example.com/a.jpg"]

    bad = plugin.api_portal_image(_Request({**query, "s": "bad"}))
    assert bad.status_code == 403


def test_portal_append_image_api_key_uses_proper_separator(monkeypatch) -> None:
    """无 query 参数的 Emby 图片地址应使用 ? 拼接 api_key，已有 query 时使用 &。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)

    class _Helper:
        def get_configs(self) -> Dict[str, Any]:
            return {
                "Emby": SimpleNamespace(
                    config={"host": "http://emby.local:8096", "apikey": "secret-key"}
                )
            }

    monkeypatch.setattr(plugin_module, "MediaServerHelper", lambda: _Helper())
    assert (
        plugin._portal_append_image_api_key(
            "http://emby.local:8096/Items/1/Images/Primary"
        )
        == "http://emby.local:8096/Items/1/Images/Primary?api_key=secret-key"
    )
    assert (
        plugin._portal_append_image_api_key(
            "http://emby.local:8096/Items/1/Images/Primary?tag=abc"
        )
        == "http://emby.local:8096/Items/1/Images/Primary?tag=abc&api_key=secret-key"
    )


def test_portal_media_trending_maps_and_falls_back(monkeypatch) -> None:
    """热门影视接口支持 TMDB/豆瓣回退、签名图片代理与缓存。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)
    token = _portal_token(plugin)
    headers = {"authorization": f"Bearer {token}"}
    calls: List[tuple] = []

    class _Recommend:
        def tmdb_trending(self, page: int = 1) -> List[Dict[str, Any]]:
            calls.append(("tmdb_trending", page))
            return [
                {
                    "title": "沙丘2",
                    "year": "2024",
                    "type": "电影",
                    "tmdb_id": 693134,
                    "poster_path": "https://image.tmdb.org/t/p/original/dune.jpg",
                    "overview": "沙漠史诗",
                    "vote_average": 8.4,
                }
            ]

        def tmdb_movies(self, page: int = 1) -> List[Dict[str, Any]]:
            calls.append(("tmdb_movies", page))
            return []

        def douban_movie_hot(self, page: int = 1) -> List[Dict[str, Any]]:
            calls.append(("douban_movie_hot", page))
            return [
                {
                    "title": "热辣滚烫",
                    "release_date": "2024-02-10",
                    "douban_id": "36081094",
                    "poster_path": "https://img.doubanio.com/a.jpg",
                    "vote_average": 7.8,
                }
            ]

    monkeypatch.setattr(plugin_module, "RecommendChain", lambda: _Recommend())

    unauth = asyncio.run(plugin.api_portal_media_trending(_PortalRequest("GET")))
    assert unauth.status_code == 401

    first = asyncio.run(
        plugin.api_portal_media_trending(
            _PortalRequest("GET", headers=headers, query={"category": "all"})
        )
    )
    assert first.status_code == 200
    data = json.loads(first.body)["data"]
    assert data["category"] == "all"
    assert len(data["items"]) == 1
    assert data["items"][0]["title"] == "沙丘2"
    assert data["items"][0]["media_source"] == "themoviedb"
    assert data["items"][0]["media_id"] == "693134"
    assert data["items"][0]["poster"].startswith(
        "/api/v1/plugin/WechatSubscribe/portal/image?u="
    )

    # 命中缓存不再重复调用 RecommendChain
    second = asyncio.run(
        plugin.api_portal_media_trending(
            _PortalRequest("GET", headers=headers, query={"category": "all"})
        )
    )
    assert second.status_code == 200
    assert calls == [("tmdb_trending", 1)]

    # TMDB 热门电影为空时自动回退豆瓣热门电影
    fallback = asyncio.run(
        plugin.api_portal_media_trending(
            _PortalRequest("GET", headers=headers, query={"category": "movie"})
        )
    )
    assert fallback.status_code == 200
    fb_items = json.loads(fallback.body)["data"]["items"]
    assert fb_items[0]["title"] == "热辣滚烫"
    assert fb_items[0]["year"] == "2024"
    assert fb_items[0]["media_source"] == "douban"
    assert fb_items[0]["media_id"] == "36081094"


def test_portal_media_calendar_and_detail(monkeypatch) -> None:
    plugin = WechatSubscribe()
    plugin._init_state()
    plugin._enabled = True
    token = plugin._portal_issue_session("u1", "aBER", "家里 Emby")
    headers = {"authorization": f"Bearer {token}"}

    class _Recommend:
        def bangumi_calendar(self) -> List[Dict[str, Any]]:
            return [
                {
                    "title": "葬送的芙莉莲",
                    "type": "电视剧",
                    "media_source": "themoviedb",
                    "media_id": "209867",
                    "air_weekday": 5,
                    "first_air_date": "2023-09-29",
                    "vote_average": 8.9,
                    "overview": "勇者一行人的旅途余韵。",
                }
            ]

        def tmdb_tvs(self, page: int = 1) -> List[Dict[str, Any]]:
            return [
                {
                    "title": "三体",
                    "type": "电视剧",
                    "tmdb_id": 108545,
                    "first_air_date": "2024-03-21",
                    "vote_average": 8.5,
                    "overview": "纳米科学家发现物理规律异常。",
                }
            ]

    monkeypatch.setattr(plugin_module, "RecommendChain", lambda: _Recommend())

    cal_resp = asyncio.run(
        plugin.api_portal_media_calendar(_PortalRequest("GET", headers=headers))
    )
    assert cal_resp.status_code == 200
    cal_data = json.loads(cal_resp.body)["data"]
    assert len(cal_data["days"]) == 7
    assert any(day["is_today"] for day in cal_data["days"])
    fri = next(day for day in cal_data["days"] if day["weekday"] == 5)
    assert any(item["title"] == "葬送的芙莉莲" for item in fri["items"])

    class _DetailChain:
        def recognize_media(
            self,
            meta=None,
            mtype=None,
            media_source=None,
            media_id=None,
            episode_group=None,
            cache=True,
            share_meta=None,
            music_type=None,
        ):
            assert media_source == plugin_module.MediaSource.TMDB
            assert media_id == "209867"
            return {
                "title": "葬送的芙莉莲",
                "original_title": "葬送のフリーレン",
                "year": "2023",
                "type": "电视剧",
                "media_source": "themoviedb",
                "media_id": "209867",
                "vote_average": 8.9,
                "vote_count": 1200,
                "overview": "完整简介内容",
                "first_air_date": "2023-09-29",
                "runtime": 24,
                "status": "连载中",
                "imdb_id": "tt22248376",
                "original_language": "ja",
                "spoken_languages": [{"name": "日本語"}],
                "production_companies": [{"name": "Madhouse"}],
                "genres": [{"name": "动画"}, {"name": "奇幻"}],
                "origin_country": ["JP"],
                "actors": [{"name": "种崎敦美", "character": "芙莉莲", "profile_path": "/frieren_va.jpg"}],
                "directors": [{"name": "斋藤圭一郎", "job": "导演"}],
                "number_of_seasons": 1,
                "number_of_episodes": 28,
                "season_info": [
                    {
                        "season_number": 1,
                        "name": "第 1 季",
                        "episode_count": 28,
                        "air_date": "2023-09-29",
                        "overview": "勇者一行人凯旋之后的新旅程。",
                    }
                ],
            }

        def tmdb_info(self, tmdbid=None, mtype=None, season=None):
            return {
                "episodes": [
                    {
                        "episode_number": 1,
                        "name": "冒险的终点",
                        "still_path": "/ep1.jpg",
                        "air_date": "2023-09-29",
                        "runtime": 24,
                        "vote_average": 8.6,
                    }
                ]
            }

        def media_exists(self, mediainfo=None, **kwargs):
            return {"type": "tv", "seasons": {1: [1, 2]}}

    monkeypatch.setattr(plugin_module, "MediaChain", lambda: _DetailChain())
    monkeypatch.setattr(
        plugin_module.SubscribeChain,
        "exists",
        staticmethod(lambda mediainfo=None, meta=None: True),
        raising=False,
    )
    monkeypatch.setattr(
        plugin,
        "_fetch_portal_credits",
        lambda tmdb_id, mtype: [
            {
                "name": "种崎敦美",
                "role": "芙莉莲",
                "kind": "actor",
                "avatar": "https://image.tmdb.org/t/p/w185/frieren_va.jpg",
            },
            {
                "name": "市之濑加那",
                "role": "菲伦",
                "kind": "actor",
                "avatar": "https://image.tmdb.org/t/p/w185/fern_va.jpg",
            },
        ],
    )
    detail_resp = asyncio.run(
        plugin.api_portal_media_detail(
            _PortalRequest(
                "GET",
                headers=headers,
                query={
                    "media_source": "themoviedb",
                    "media_id": "209867",
                    "type": "电视剧",
                    "title": "葬送的芙莉莲",
                },
            )
        )
    )
    assert detail_resp.status_code == 200
    detail = json.loads(detail_resp.body)["data"]
    assert detail["title"] == "葬送的芙莉莲"
    assert detail["original_title"] == "葬送のフリーレン"
    assert detail["imdb_id"] == "tt22248376"
    assert detail["studios"] == ["Madhouse"]
    assert detail["languages"] == ["日本語"]
    assert detail["genres"] == ["动画", "奇幻"]
    assert detail["actors"] == ["种崎敦美", "市之濑加那"]
    assert detail["in_library"] is True
    assert detail["subscribed"] is True
    assert detail["crew"][0]["name"] == "斋藤圭一郎"
    assert detail["crew"][0]["role"] == "导演"
    assert detail["credits"][0]["name"] == "种崎敦美"
    assert detail["credits"][0]["role"] == "芙莉莲"
    assert detail["credits"][0]["avatar"]
    assert detail["seasons"][0]["episode_count"] == 28
    assert detail["episodes"][0]["name"] == "冒险的终点"
    assert detail["episodes"][0]["still"]

    # 覆盖宿主识别缓存命中后 directors/studios 为空的剧集：通过 tmdb_info(created_by + credits.crew) 自动补齐主创团队
    class _CacheClearedDetailChain:
        def recognize_media(
            self,
            meta=None,
            mtype=None,
            media_source=None,
            media_id=None,
            episode_group=None,
            cache=True,
            share_meta=None,
            music_type=None,
        ):
            assert media_source == plugin_module.MediaSource.TMDB
            assert media_id == "108545"
            return {
                "title": "三体",
                "year": "2023",
                "type": "电视剧",
                "media_source": "themoviedb",
                "media_id": "108545",
                "tmdb_id": 108545,
                "directors": [],
                "actors": [],
            }

        def tmdb_info(self, tmdbid=None, mtype=None, season=None):
            if season is not None:
                return {"episodes": []}
            return {
                "created_by": [
                    {"name": "杨磊", "profile_path": "/yang_lei.jpg"},
                ],
                "credits": {
                    "crew": [
                        {"name": "田良良", "job": "Writer", "profile_path": "/tian.jpg"},
                        {"name": "白一骢", "job": "Executive Producer"},
                    ],
                    "cast": [
                        {"name": "张鲁一", "character": "汪淼", "profile_path": "/zly.jpg"},
                    ],
                },
                "production_companies": [{"name": "企鹅影视"}],
                "genres": [{"name": "科幻"}],
                "external_ids": {"imdb_id": "tt20242042"},
            }

    monkeypatch.setattr(plugin_module, "MediaChain", lambda: _CacheClearedDetailChain())
    monkeypatch.setattr(plugin, "_fetch_portal_credits", lambda tmdb_id, mtype: [])
    cached_resp = asyncio.run(
        plugin.api_portal_media_detail(
            _PortalRequest(
                "GET",
                headers=headers,
                query={
                    "media_source": "themoviedb",
                    "media_id": "108545",
                    "type": "电视剧",
                    "title": "三体",
                },
            )
        )
    )
    assert cached_resp.status_code == 200
    cached_detail = json.loads(cached_resp.body)["data"]
    assert [(p["name"], p["role"]) for p in cached_detail["crew"]] == [
        ("杨磊", "主创"),
        ("田良良", "编剧"),
        ("白一骢", "监制"),
    ]
    assert cached_detail["crew"][0]["avatar"]
    assert "/portal/image?" in cached_detail["crew"][0]["avatar"]
    assert cached_detail["credits"][0]["name"] == "张鲁一"
    assert cached_detail["studios"] == ["企鹅影视"]
    assert cached_detail["imdb_id"] == "tt20242042"


def test_portal_image_proxy_douban_referer_and_fallback(monkeypatch) -> None:
    """豆瓣图片代理携带防盗链 Referer 与 UA，并在主源失败时自动回退备用格式/镜像。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)
    signed = plugin._portal_image_url(
        "https://img1.doubanio.com/view/photo/s_ratio_poster/public/p2912345678.webp"
    )
    assert signed is not None
    query = {k: v[0] for k, v in parse_qs(urlparse(signed).query).items()}

    attempts: List[tuple[str, Dict[str, str]]] = []

    class _Resp:
        def __init__(self, status_code: int, content: bytes = b"", ctype: str = "image/jpeg") -> None:
            self.status_code = status_code
            self.content = content
            self.headers = {"Content-Type": ctype}

    req_metas: List[Dict[str, Any]] = []

    class _DoubanHttp:
        def __init__(self, headers: Dict[str, str] | None = None, **kwargs: Any) -> None:
            self._headers = headers or {}
            self._kwargs = dict(kwargs)

        def get_res(self, url: str) -> _Resp:
            attempts.append((url, dict(self._headers)))
            req_metas.append(dict(self._kwargs))
            # 前两次 .webp 请求模拟豆瓣 403，回退到 .jpg 后成功
            if url.endswith(".webp"):
                return _Resp(403)
            return _Resp(200, b"douban-jpg-bytes", "image/jpeg")

    monkeypatch.setattr(plugin_module, "RequestUtils", _DoubanHttp)

    class _Req:
        def __init__(self, params: Dict[str, str]) -> None:
            self.query_params = params

    resp = plugin.api_portal_image(_Req(query))
    assert resp.status_code == 200
    assert resp.body == b"douban-jpg-bytes"
    assert attempts[0][1].get("Referer") == "https://movie.douban.com/"
    assert "Mozilla/5.0" in attempts[0][1].get("User-Agent", "")
    assert "Mozilla/5.0" in str(req_metas[0].get("ua") or "")
    assert req_metas[0].get("proxies") == {"http": "", "https": ""}
    assert attempts[1][1].get("Referer") == "https://m.douban.com/"
    assert attempts[2][0].endswith(".jpg")


def test_portal_trending_showing_douban_poster_variants(monkeypatch) -> None:
    """正在热映接口兼容豆瓣 pic/cover_url/协议相对路径、宿主代理图解包与 TMDB 相对路径海报。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, _store = _portal_plugin(monkeypatch)
    token = _portal_token(plugin)
    headers = {"authorization": f"Bearer {token}"}

    class _Recommend:
        def douban_movie_showing(self, page: int = 1) -> List[Dict[str, Any]]:
            return [
                {
                    "title": "片甲",
                    "douban_id": "1001",
                    "pic": {"normal": "//img3.doubanio.com/view/photo/s_ratio_poster/public/p1.jpg"},
                },
                {
                    "title": "片乙",
                    "tmdb_id": "2002",
                    "poster_path": "/tmdb_rel.jpg",
                },
                {
                    "title": "片丙",
                    "douban_id": "3003",
                    "poster_path": "/api/v1/system/img/0?imgurl=https%3A%2F%2Fimg2.doubanio.com%2Fp3.jpg",
                },
            ]

    monkeypatch.setattr(plugin_module, "RecommendChain", lambda: _Recommend())
    resp = asyncio.run(
        plugin.api_portal_media_trending(
            _PortalRequest("GET", headers=headers, query={"category": "showing"})
        )
    )
    assert resp.status_code == 200
    items = json.loads(resp.body)["data"]["items"]
    assert len(items) == 3
    for item in items:
        assert item["poster"] and item["poster"].startswith("/api/v1/plugin/WechatSubscribe/portal/image?u=")
    # 验证协议相对路径已补齐 https:，TMDB 相对路径已补齐域名前缀，宿主内部图片代理已解包
    decoded = []
    for item in items:
        u = parse_qs(urlparse(item["poster"]).query)["u"][0]
        decoded.append(base64.urlsafe_b64decode((u + "=" * (-len(u) % 4)).encode("ascii")).decode("utf-8"))
    assert decoded[0] == "https://img3.doubanio.com/view/photo/s_ratio_poster/public/p1.jpg"
    assert decoded[1] == "https://image.tmdb.org/t/p/w500/tmdb_rel.jpg"
    assert decoded[2] == "https://img2.doubanio.com/p3.jpg"


def test_portal_emby_bind_unbind_and_wizarr_protection(monkeypatch) -> None:
    """白名单用户可通过 Emby 账号密码验证绑定/解绑，绝不保存密码且不受 Wizarr 同步覆盖。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, store = _portal_plugin(monkeypatch, identities={})
    plugin._openids = {"openid-wl"}
    plugin._emby_auto_authorize = True

    class _FakeConf:
        def __init__(self, name: str, stype: str, host: str, apikey: str) -> None:
            self.name = name
            self.type = stype
            self.enabled = True
            self.config = {"host": host, "apikey": apikey}

    class _FakeHelper:
        def get_configs(self):
            return {
                "HomeEmby": _FakeConf("HomeEmby", "emby", "http://emby.local:8096", "secret-key-1"),
                "BackupEmby": _FakeConf("BackupEmby", "emby", "https://emby2.local", "secret-key-2"),
            }

    monkeypatch.setattr(plugin_module, "MediaServerHelper", lambda: _FakeHelper())

    auth_calls = []

    class _FakeResp:
        def __init__(self, status_code: int, body: dict) -> None:
            self.status_code = status_code
            self._body = body

        def json(self):
            return self._body

    class _FakeRequestUtils:
        def __init__(self, headers=None, timeout=None, **_kwargs) -> None:
            self.headers = headers or {}
            self.timeout = timeout

        def post_res(self, url: str, json=None, allow_redirects=False):
            auth_calls.append((url, dict(self.headers), dict(json or {})))
            if (json or {}).get("Username") == "aber" and (json or {}).get("Pw") == "s3cr3t!":
                return _FakeResp(
                    200,
                    {
                        "User": {
                            "Name": "AberReal",
                            "Id": "u-42",
                            "PrimaryImageTag": "tag-999",
                        },
                        "AccessToken": "emby-temp-token-must-not-be-saved",
                    },
                )
            return _FakeResp(401, {"Message": "Invalid username or password"})

    monkeypatch.setattr(plugin_module, "RequestUtils", _FakeRequestUtils)

    # 1) 白名单用户登录，初始未绑定 Emby，且 payload 带出可选服务器列表
    token = _portal_token(plugin, openid="openid-wl")
    headers = {"authorization": f"Bearer {token}"}
    me0 = asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=headers)))
    assert me0.status_code == 200
    me0_data = json.loads(me0.body)["data"]
    assert me0_data["username"] == "已授权用户"
    assert me0_data.get("emby_bound") is None
    assert me0_data["emby_servers"] == ["HomeEmby", "BackupEmby"]

    # 2) 错误密码返回 422（不与门户会话失效 401 混淆）
    bad = asyncio.run(
        plugin.api_portal_emby_bind(
            _PortalRequest(
                "POST",
                headers=headers,
                body={"username": "aber", "password": "wrong", "server": "HomeEmby"},
            )
        )
    )
    assert bad.status_code == 422
    assert "用户名或密码错误" in json.loads(bad.body)["message"]

    # 3) 正确账号密码验证并绑定，返回真实 Emby 用户名、服务器与签名代理头像
    ok = asyncio.run(
        plugin.api_portal_emby_bind(
            _PortalRequest(
                "POST",
                headers=headers,
                body={"username": "aber", "password": "s3cr3t!", "server": "HomeEmby"},
            )
        )
    )
    assert ok.status_code == 200
    bound = json.loads(ok.body)["data"]
    assert bound["username"] == "AberReal"
    assert bound["server"] == "HomeEmby"
    assert bound["emby_bound"] is True
    assert bound["emby_source"] == "manual"
    assert bound["can_unbind_emby"] is True
    assert bound["avatar"].startswith("/api/v1/plugin/WechatSubscribe/portal/image?u=")

    # 解码签名头像 URL，确认不包含 API Key 且指向正确 Emby 头像地址
    u_param = parse_qs(urlparse(bound["avatar"]).query)["u"][0]
    raw_avatar = base64.urlsafe_b64decode(
        (u_param + "=" * (-len(u_param) % 4)).encode("ascii")
    ).decode("utf-8")
    assert raw_avatar == "http://emby.local:8096/emby/Users/u-42/Images/Primary?tag=tag-999&maxHeight=200&quality=90"
    assert "secret-key-1" not in raw_avatar

    # 确认密码与 Emby AccessToken 绝未落盘
    serialized_store = json.dumps(store, ensure_ascii=False)
    assert "s3cr3t!" not in serialized_store
    assert "emby-temp-token-must-not-be-saved" not in serialized_store

    # 4) 后续 /portal/api/me 立即返回最新身份与头像
    me1 = asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=headers)))
    assert me1.status_code == 200
    me1_data = json.loads(me1.body)["data"]
    assert me1_data["username"] == "AberReal"
    assert me1_data["server"] == "HomeEmby"
    assert me1_data["avatar"] == bound["avatar"]

    # 5) Wizarr 同步时即使 Emby 用户不在 Wizarr 列表中，手动绑定记录也不会被删除或覆盖
    monkeypatch.setattr(plugin, "_wizarr_get", lambda _path: ({"invitations": []}, None))
    plugin._sync_emby_identities(
        users=[{"id": "w-1", "username": "other-user", "server": "HomeEmby"}],
    )
    assert store["emby_identities"]["openid-wl"]["username"] == "AberReal"
    assert store["emby_identities"]["openid-wl"]["source"] == "manual"

    # 6) 白名单用户解绑后平滑回退到白名单身份，会话保持有效
    unbind = asyncio.run(
        plugin.api_portal_emby_unbind(_PortalRequest("POST", headers=headers, body={}))
    )
    assert unbind.status_code == 200
    after_unbind = json.loads(unbind.body)["data"]
    assert after_unbind["username"] == "已授权用户"
    assert after_unbind.get("emby_bound") is None
    assert after_unbind.get("avatar") is None
    assert "openid-wl" not in store.get("emby_identities", {})

    # 7) 非白名单用户仅靠 Emby 授权时，不允许直接解绑以防自锁，但可更换账号
    store["emby_identities"] = {
        "openid-emby-only": {
            "openid": "openid-emby-only",
            "username": "old_user",
            "server": "HomeEmby",
            "source": "wizarr",
        }
    }
    token2 = _portal_token(plugin, openid="openid-emby-only")
    headers2 = {"authorization": f"Bearer {token2}"}
    me2 = asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=headers2)))
    me2_data = json.loads(me2.body)["data"]
    assert me2_data["emby_bound"] is True
    assert me2_data.get("can_unbind_emby") is None

    blocked_unbind = asyncio.run(
        plugin.api_portal_emby_unbind(_PortalRequest("POST", headers=headers2, body={}))
    )
    assert blocked_unbind.status_code == 400
    assert "无法直接解绑" in json.loads(blocked_unbind.body)["message"]

    rebind = asyncio.run(
        plugin.api_portal_emby_bind(
            _PortalRequest(
                "POST",
                headers=headers2,
                body={"username": "aber", "password": "s3cr3t!", "server": "HomeEmby"},
            )
        )
    )
    assert rebind.status_code == 200
    assert json.loads(rebind.body)["data"]["username"] == "AberReal"


def test_portal_emby_avatar_sync_and_image_proxy(monkeypatch) -> None:
    """Wizarr 关联用户与手动绑定用户均能自动同步/刷新 Emby 头像，且图片代理兼容内网直连与非 AVIF。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, store = _portal_plugin(
        monkeypatch,
        identities={
            "openid-wiz": {
                "openid": "openid-wiz",
                "username": "WizUser",
                "server": "WizarrServerAlias",
                "source": "wizarr",
            }
        },
    )
    plugin._openids = {"openid-wiz"}
    plugin._emby_auto_authorize = True

    class _FakeConf:
        def __init__(self, name: str, stype: str, host: str, apikey: str) -> None:
            self.name = name
            self.type = stype
            self.enabled = True
            self.config = {"host": host, "apikey": apikey}

    class _FakeHelper:
        def get_configs(self):
            return {
                "HomeEmby": _FakeConf("HomeEmby", "emby", "http://192.168.1.10:8096", "emby-secret"),
            }

    monkeypatch.setattr(plugin_module, "MediaServerHelper", lambda: _FakeHelper())

    current_tag = {"value": "tag-v1"}
    get_calls: List[Tuple[str, Dict[str, Any], Any]] = []

    class _FakeResp:
        def __init__(
            self,
            status_code: int,
            body: Any = None,
            content: bytes = b"",
            headers: Optional[Dict[str, str]] = None,
        ) -> None:
            self.status_code = status_code
            self._body = body
            self.content = content
            self.headers = headers or {}

        def json(self):
            return self._body

    class _FakeRequestUtils:
        def __init__(self, headers=None, proxies=None, **_kwargs) -> None:
            self.headers = dict(headers or {})
            self.proxies = proxies

        def get_res(self, url: str):
            get_calls.append((url, dict(self.headers), self.proxies))
            if "/emby/Users/u-wiz/Images/Primary" in url or "/emby/Users/u-notags/Images/Primary" in url:
                return _FakeResp(
                    200,
                    content=b"\x89PNG\r\n\x1a\nfake-avatar",
                    headers={"Content-Type": "image/png"},
                )
            if "/emby/Users/u-wiz" in url:
                return _FakeResp(
                    200,
                    body={"Id": "u-wiz", "Name": "WizUser", "PrimaryImageTag": current_tag["value"]},
                )
            if "/emby/Users/u-notags" in url:
                return _FakeResp(
                    200,
                    body={"Id": "u-notags", "Name": "NoTagUser", "PrimaryImageTag": ""},
                )
            if "/emby/Users" in url:
                return _FakeResp(
                    200,
                    body=[
                        {"Id": "u-wiz", "Name": "WizUser", "PrimaryImageTag": current_tag["value"]},
                    ],
                )
            return _FakeResp(404)

        def post_res(self, url: str, json=None, allow_redirects=False):
            if (json or {}).get("Username") == "notags":
                return _FakeResp(
                    200,
                    body={
                        "User": {"Id": "u-notags", "Name": "NoTagUser"},
                        "AccessToken": "ephemeral-token",
                    },
                )
            return _FakeResp(401)

    monkeypatch.setattr(plugin_module, "RequestUtils", _FakeRequestUtils)

    # 1) 已有 Wizarr 关联账号（无 emby_user_id/avatar_tag 且服务器别名不同）请求 /api/me 自动同步头像
    token = _portal_token(plugin, openid="openid-wiz")
    headers = {"authorization": f"Bearer {token}"}
    me1 = asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=headers)))
    assert me1.status_code == 200
    data1 = json.loads(me1.body)["data"]
    assert data1["avatar"].startswith("/api/v1/plugin/WechatSubscribe/portal/image?u=")
    assert store["emby_identities"]["openid-wiz"]["emby_user_id"] == "u-wiz"
    assert store["emby_identities"]["openid-wiz"]["avatar_tag"] == "tag-v1"

    # 2) 图片代理拉取该头像：注入 X-Emby-Token + api_key、直连绕过环境代理、且不请求 AVIF
    qs = parse_qs(urlparse(data1["avatar"]).query)
    img_res = plugin.api_portal_image(
        _PortalRequest("GET", query={"u": qs["u"][0], "s": qs["s"][0]})
    )
    assert img_res.status_code == 200
    assert img_res.media_type == "image/png"
    img_call = [c for c in get_calls if "/Images/Primary" in c[0]][-1]
    assert "api_key=emby-secret" in img_call[0]
    assert img_call[1].get("X-Emby-Token") == "emby-secret"
    assert "image/avif" not in img_call[1].get("Accept", "")
    assert img_call[2] == {"http": "", "https": ""}

    # 3) Emby 更换头像后，/api/me?refresh=1 强制刷新并同步最新 tag
    current_tag["value"] = "tag-v2"
    me2 = asyncio.run(
        plugin.api_portal_me(_PortalRequest("GET", headers=headers, query={"refresh": "1"}))
    )
    assert me2.status_code == 200
    data2 = json.loads(me2.body)["data"]
    assert data2["avatar"] != data1["avatar"]
    assert store["emby_identities"]["openid-wiz"]["avatar_tag"] == "tag-v2"

    # 4) AuthenticateByName 未返回 PrimaryImageTag 但头像端点存在图片时，探测并同步头像
    bind_res = asyncio.run(
        plugin.api_portal_emby_bind(
            _PortalRequest(
                "POST",
                headers=headers,
                body={"username": "notags", "password": "pw", "server": "HomeEmby"},
            )
        )
    )
    assert bind_res.status_code == 200
    bind_data = json.loads(bind_res.body)["data"]
    assert bind_data["username"] == "NoTagUser"
    assert bind_data["avatar"].startswith("/api/v1/plugin/WechatSubscribe/portal/image?u=")
    assert "ephemeral-token" not in json.dumps(store, ensure_ascii=False)


def test_direct_emby_register_invite_codes_and_full_flows(monkeypatch) -> None:
    """一次性邀请码管理、登录页与「我的」页直连 Emby 注册、模板权限收紧、失败回滚与权限回收。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin, store = _portal_plugin(monkeypatch, identities={})
    plugin._mini_appid = "wx-mini-app"
    plugin._mini_appsecret = "wx-mini-secret"
    plugin._openids = {"openid-wl"}
    plugin._emby_register_template_user = "TemplateUser"
    plugin._emby_public_url = "https://emby.example.com"
    plugin._emby_notify = True
    plugin._emby_auto_authorize = False  # 直连邀请码注册不依赖 Wizarr 自动授权开关

    sent_notices = []
    plugin.post_message = lambda **kwargs: sent_notices.append(kwargs)

    class _FakeConf:
        def __init__(self, name: str, stype: str, host: str, apikey: str) -> None:
            self.name = name
            self.type = stype
            self.enabled = True
            self.config = {"host": host, "apikey": apikey}

    class _FakeHelper:
        def get_configs(self):
            return {
                "HomeEmby": _FakeConf("HomeEmby", "emby", "http://emby.local:8096", "admin-key-1"),
            }

    monkeypatch.setattr(plugin_module, "MediaServerHelper", lambda: _FakeHelper())
    monkeypatch.setattr(
        plugin,
        "_exchange_mini_code",
        lambda appid, secret, js_code: f"subj-{js_code}",
    )

    emby_users: Dict[str, Dict[str, Any]] = {
        "u-tpl": {
            "Id": "u-tpl",
            "Name": "TemplateUser",
            "Policy": {
                "IsAdministrator": True,
                "EnableContentDeletion": True,
                "EnableAllFolders": False,
                "EnabledFolders": ["lib-movie", "lib-tv"],
                "EnableRemoteAccess": True,
            },
        },
        "u-exist": {
            "Id": "u-exist",
            "Name": "TakenName",
            "Policy": {"IsAdministrator": False, "IsDisabled": False},
        },
    }
    fail_password_once = {"flag": False}
    deleted_ids: List[str] = []
    next_id = {"n": 1}

    class _FakeResp:
        def __init__(self, status_code: int, body=None) -> None:
            self.status_code = status_code
            self._body = body

        def json(self):
            return self._body

    class _FakeRequestUtils:
        def __init__(self, headers=None, timeout=None, **_kwargs) -> None:
            self.headers = headers or {}
            self.timeout = timeout

        def get_res(self, url: str):
            assert self.headers.get("X-Emby-Token") == "admin-key-1"
            if url.endswith("/emby/Users"):
                return _FakeResp(200, list(emby_users.values()))
            for uid, uobj in emby_users.items():
                if url.endswith(f"/emby/Users/{uid}"):
                    return _FakeResp(200, uobj)
            if "/emby/Users/" in url:
                return _FakeResp(404, {})
            return _FakeResp(404, {})

        def post_res(self, url: str, json=None, allow_redirects=False):
            assert self.headers.get("X-Emby-Token") == "admin-key-1"
            payload = dict(json or {})
            if url.endswith("/emby/Users/New"):
                uid = f"u-new-{next_id['n']}"
                next_id["n"] += 1
                obj = {
                    "Id": uid,
                    "Name": payload["Name"],
                    "Policy": {"IsAdministrator": False, "IsDisabled": False},
                }
                emby_users[uid] = obj
                return _FakeResp(200, obj)
            if url.endswith("/Password"):
                if fail_password_once["flag"]:
                    fail_password_once["flag"] = False
                    return _FakeResp(500, {})
                return _FakeResp(204, {})
            if url.endswith("/Policy"):
                uid = url.split("/emby/Users/", 1)[1].split("/Policy", 1)[0]
                if uid in emby_users:
                    emby_users[uid]["Policy"] = payload
                    return _FakeResp(204, {})
                return _FakeResp(404, {})
            return _FakeResp(404, {})

        def delete_res(self, url: str):
            uid = url.split("/emby/Users/", 1)[1]
            deleted_ids.append(uid)
            emby_users.pop(uid, None)
            return _FakeResp(204, {})

    monkeypatch.setattr(plugin_module, "RequestUtils", _FakeRequestUtils)

    # 1) 生成一次性邀请码 + 合并配置邀请码 + 详情页表格展示
    gen = plugin.api_invite_create(count=2)
    assert gen["success"] is True
    code1, code2 = gen["data"]["codes"]
    assert len(code1) == 10 and code1 != code2
    plugin._sync_config_register_invites(plugin._parse_invite_codes("MANUAL01\nmanual02"))
    page_json = json.dumps(plugin.get_page(), ensure_ascii=False)
    assert code1 in page_json and "MANUAL01" in page_json and "未使用" in page_json

    # 2) 登录页直连注册：无效码拒绝
    bad_res = asyncio.run(
        plugin.api_portal_emby_register(
            _PortalRequest(
                "POST",
                body={
                    "js_code": "wx-u1",
                    "invite_code": "NOPE9999",
                    "username": "alice",
                    "password": "password123",
                },
            )
        )
    )
    assert bad_res.status_code == 403

    # 3) 登录页直连注册：重名返回 409 且不消耗邀请码
    dup_res = asyncio.run(
        plugin.api_portal_emby_register(
            _PortalRequest(
                "POST",
                body={
                    "js_code": "wx-u1",
                    "invite_code": code1,
                    "username": "takenname",
                    "password": "password123",
                },
            )
        )
    )
    assert dup_res.status_code == 409
    assert store["emby_register_invites"][code1]["status"] == "unused"

    # 4) 设置密码失败时回滚删除 Emby 半成品账号，且不消耗邀请码
    fail_password_once["flag"] = True
    rb_res = asyncio.run(
        plugin.api_portal_emby_register(
            _PortalRequest(
                "POST",
                body={
                    "js_code": "wx-u1",
                    "invite_code": code1,
                    "username": "alice",
                    "password": "password123",
                },
            )
        )
    )
    assert rb_res.status_code == 502
    assert len(deleted_ids) == 1
    assert deleted_ids[0] not in emby_users
    assert store["emby_register_invites"][code1]["status"] == "unused"

    # 5) 正常注册成功：复制模板媒体库权限、强制关闭管理员/删库、消耗一次性码、自动微信登录并通知
    ok_res = asyncio.run(
        plugin.api_portal_emby_register(
            _PortalRequest(
                "POST",
                body={
                    "js_code": "wx-u1",
                    "invite_code": code1.lower(),
                    "username": "alice",
                    "password": "password123",
                },
            )
        )
    )
    assert ok_res.status_code == 200
    ok_body = json.loads(ok_res.body)["data"]
    assert ok_body["token"]
    assert ok_body["emby_url"] == "https://emby.example.com"
    assert ok_body["user"]["username"] == "alice"
    assert ok_body["user"]["emby_source"] == "emby_register"
    assert ok_body["user"]["wechat_linked"] is True
    assert store["emby_register_invites"][code1]["status"] == "used"
    assert store["emby_register_invites"][code1]["used_by"] == "alice"
    assert "password123" not in json.dumps(store, ensure_ascii=False)
    assert len(sent_notices) == 1 and "alice" in sent_notices[0]["text"]

    created_uid = next(uid for uid, u in emby_users.items() if u["Name"] == "alice")
    created_policy = emby_users[created_uid]["Policy"]
    assert created_policy["IsAdministrator"] is False
    assert created_policy["EnableContentDeletion"] is False
    assert created_policy["EnabledFolders"] == ["lib-movie", "lib-tv"]

    # 重新同步配置里的同一邀请码不得把已使用状态重置回 unused
    plugin._sync_config_register_invites((code1,))
    assert store["emby_register_invites"][code1]["status"] == "used"

    # 6) 已核销的邀请码不可被其他人二次使用
    reuse_res = asyncio.run(
        plugin.api_portal_emby_register(
            _PortalRequest(
                "POST",
                body={
                    "js_code": "wx-u2",
                    "invite_code": code1,
                    "username": "bob",
                    "password": "password123",
                },
            )
        )
    )
    assert reuse_res.status_code == 403

    # 7) 同一微信账号不可再注册第二个账号（不消耗 code2）
    second_res = asyncio.run(
        plugin.api_portal_emby_register(
            _PortalRequest(
                "POST",
                body={
                    "js_code": "wx-u1",
                    "invite_code": code2,
                    "username": "alice2",
                    "password": "password123",
                },
            )
        )
    )
    assert second_res.status_code == 409
    assert store["emby_register_invites"][code2]["status"] == "unused"

    # 8) Wizarr 同步空用户列表不得误删 source == "emby_register" 身份
    monkeypatch.setattr(plugin, "_wizarr_get", lambda _path: ({"invitations": []}, ""))
    plugin._sync_emby_identities([])
    alice_openid = store["emby_register_invites"][code1]["openid"]
    assert alice_openid in store["emby_identities"]

    # 9) 「我的」页已登录白名单用户凭一次性邀请码直连注册
    wl_token = plugin._create_portal_session(
        "openid-wl",
        {"openid": "openid-wl", "username": "已授权用户", "server": "", "whitelist": True},
    )
    me_reg = asyncio.run(
        plugin.api_portal_me_emby_register(
            _PortalRequest(
                "POST",
                headers={"authorization": f"Bearer {wl_token}"},
                body={
                    "invite_code": code2,
                    "username": "wl_user",
                    "password": "password123",
                },
            )
        )
    )
    assert me_reg.status_code == 200
    me_reg_data = json.loads(me_reg.body)["data"]
    assert me_reg_data["user"]["username"] == "wl_user"
    assert me_reg_data["user"]["emby_source"] == "emby_register"
    assert store["emby_register_invites"][code2]["status"] == "used"

    # 10) Emby 后台删除该用户后，/api/me?refresh=1 自动收回权限并失效会话
    emby_users.pop(created_uid, None)
    revoked_me = asyncio.run(
        plugin.api_portal_me(
            _PortalRequest(
                "GET",
                headers={"authorization": f"Bearer {ok_body['token']}"},
                query={"refresh": "1"},
            )
        )
    )
    assert revoked_me.status_code == 401
    assert alice_openid not in store["emby_identities"]

    # 11) 清理已使用邀请码
    cleanup_res = plugin.api_invite_delete(clear_used=True)
    assert cleanup_res["success"] is True
    assert cleanup_res["data"]["removed"] == 2
    assert code1 not in store["emby_register_invites"]
    assert "MANUAL01" in store["emby_register_invites"]


def test_portal_admin_center_auth_users_and_invites(monkeypatch) -> None:
    """验证小程序管理中心鉴权、防误删管理员护栏、用户启停/改密/解绑踢下线/删号及邀请码管理。"""
    plugin = WechatSubscribe()
    import app.plugins.wechatsubscribe as plugin_module

    store: Dict[str, Any] = {}
    monkeypatch.setattr(plugin, "get_data", lambda key: store.get(key))
    monkeypatch.setattr(plugin, "save_data", lambda key, val: store.__setitem__(key, val))

    plugin.init_plugin(
        {
            "enabled": True,
            "portal_enabled": True,
            "mini_appid": "wx1",
            "openids": "openid-override-admin",
            "emby_register_server": "主 Emby",
            "portal_admin_openids": "openid-override-admin",
        }
    )

    monkeypatch.setattr(
        plugin,
        "_portal_emby_auth_targets",
        lambda: [
            {
                "name": "主 Emby",
                "type": "emby",
                "host": "http://emby.local:8096",
                "apikey": "admin-secret-key",
            }
        ],
    )

    emby_users: Dict[str, Dict[str, Any]] = {
        "uid-admin": {
            "Id": "uid-admin",
            "Name": "BossAdmin",
            "LastActivityDate": "2026-04-17T08:30:00.0000000Z",
            "Policy": {"IsAdministrator": True, "IsDisabled": False},
        },
        "uid-admin2": {
            "Id": "uid-admin2",
            "Name": "CoAdmin",
            "LastActivityDate": "2026-04-16T10:00:00.0000000Z",
            "Policy": {"IsAdministrator": True, "IsDisabled": False},
        },
        "uid-alice": {
            "Id": "uid-alice",
            "Name": "alice",
            "LastActivityDate": "2026-04-17T09:12:00.0000000Z",
            "Policy": {"IsAdministrator": False, "IsDisabled": False},
        },
        "uid-bob": {
            "Id": "uid-bob",
            "Name": "bob",
            "LastActivityDate": "",
            "Policy": {"IsAdministrator": False, "IsDisabled": False},
        },
    }
    password_calls: List[Tuple[str, Dict[str, Any]]] = []

    class _FakeResp:
        def __init__(self, status_code: int, payload: Any = None) -> None:
            self.status_code = status_code
            self._payload = payload

        def json(self) -> Any:
            return self._payload

    class _FakeReq:
        def __init__(self, headers=None, timeout=10, **_kwargs) -> None:
            self.headers = headers or {}

        def get_res(self, url: str, **_kwargs):
            assert self.headers.get("X-Emby-Token") == "admin-secret-key"
            if url.endswith("/emby/Users"):
                return _FakeResp(200, list(emby_users.values()))
            if "/emby/Users/" in url:
                uid = url.rsplit("/emby/Users/", 1)[1].split("/", 1)[0]
                if uid in emby_users:
                    return _FakeResp(200, emby_users[uid])
                return _FakeResp(404, {})
            return _FakeResp(404, {})

        def post_res(self, url: str, json=None, **_kwargs):
            assert self.headers.get("X-Emby-Token") == "admin-secret-key"
            if "/emby/Users/" in url and url.endswith("/Policy"):
                uid = url.split("/emby/Users/", 1)[1].split("/", 1)[0]
                if uid not in emby_users:
                    return _FakeResp(404, {})
                emby_users[uid]["Policy"] = dict(json or {})
                return _FakeResp(204, {})
            if "/emby/Users/" in url and url.endswith("/Password"):
                uid = url.split("/emby/Users/", 1)[1].split("/", 1)[0]
                if uid not in emby_users:
                    return _FakeResp(404, {})
                password_calls.append((uid, dict(json or {})))
                return _FakeResp(204, {})
            return _FakeResp(404, {})

        def delete_res(self, url: str, **_kwargs):
            assert self.headers.get("X-Emby-Token") == "admin-secret-key"
            if "/emby/Users/" in url:
                uid = url.rsplit("/emby/Users/", 1)[1].split("/", 1)[0]
                if uid in emby_users:
                    emby_users.pop(uid)
                    return _FakeResp(204, {})
            return _FakeResp(404, {})

    monkeypatch.setattr(plugin_module, "RequestUtils", _FakeReq)

    # 预置门户绑定与微信关联：BossAdmin、alice 已绑定并关联小程序微信
    store["emby_identities"] = {
        "openid-admin": {
            "openid": "openid-admin",
            "username": "BossAdmin",
            "server": "主 Emby",
            "emby_user_id": "uid-admin",
            "source": "manual",
        },
        "mini:alice123": {
            "openid": "mini:alice123",
            "username": "alice",
            "server": "主 Emby",
            "emby_user_id": "uid-alice",
            "source": "emby_register",
        },
    }
    store["portal_mini_links"] = {
        "openid-admin": {"appid": "wx1", "subject": "sub-admin", "id": "link-admin"},
        "mini:alice123": {"appid": "wx1", "subject": "sub-alice", "id": "link-alice"},
    }

    admin_token = plugin._create_portal_session(
        "openid-admin", store["emby_identities"]["openid-admin"], "link-admin"
    )
    alice_token = plugin._create_portal_session(
        "mini:alice123", store["emby_identities"]["mini:alice123"], "link-alice"
    )
    override_token = plugin._create_portal_session(
        "openid-override-admin",
        {"openid": "openid-override-admin", "username": "已授权用户", "server": "", "whitelist": True},
    )
    admin_hdr = {"authorization": f"Bearer {admin_token}"}
    alice_hdr = {"authorization": f"Bearer {alice_token}"}
    override_hdr = {"authorization": f"Bearer {override_token}"}

    # 1) 普通用户访问 /api/me 不带 is_admin，且调用管理接口返回 403
    alice_me = asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=alice_hdr)))
    assert alice_me.status_code == 200
    assert json.loads(alice_me.body)["data"].get("is_admin") is not True

    for call in (
        plugin.api_portal_admin_users(_PortalRequest("GET", headers=alice_hdr)),
        plugin.api_portal_admin_invites(_PortalRequest("GET", headers=alice_hdr)),
        plugin.api_portal_admin_user_toggle(
            _PortalRequest("POST", headers=alice_hdr, body={"user_id": "uid-bob", "disabled": True})
        ),
    ):
        resp = asyncio.run(call)
        assert resp.status_code == 403

    # 2) Emby 管理员 /api/me 返回 is_admin=True，且能拉取聚合后的用户列表
    admin_me = asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=admin_hdr)))
    assert admin_me.status_code == 200
    assert json.loads(admin_me.body)["data"]["is_admin"] is True

    users_res = asyncio.run(plugin.api_portal_admin_users(_PortalRequest("GET", headers=admin_hdr)))
    assert users_res.status_code == 200
    users_data = json.loads(users_res.body)["data"]
    assert users_data["server"] == "主 Emby"
    assert users_data["stats"] == {"total": 4, "active": 4, "disabled": 0, "admin": 2, "linked": 2}
    alice_row = next(u for u in users_data["items"] if u["id"] == "uid-alice")
    boss_row = next(u for u in users_data["items"] if u["id"] == "uid-admin")
    assert alice_row["wechat_linked"] is True and alice_row["portal_linked"] is True
    assert alice_row["source"] == "emby_register" and alice_row["is_self"] is False
    assert boss_row["is_admin"] is True and boss_row["is_self"] is True

    # 3) 安全护栏：禁止禁用/改密/删除自己或其他管理员
    for bad_call in (
        plugin.api_portal_admin_user_toggle(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-admin", "disabled": True})
        ),
        plugin.api_portal_admin_user_toggle(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-admin2", "disabled": True})
        ),
        plugin.api_portal_admin_user_password(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-admin2", "password": "newpass123"})
        ),
        plugin.api_portal_admin_user_delete(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-admin2"})
        ),
    ):
        resp = asyncio.run(bad_call)
        assert resp.status_code == 403

    # 4) 禁用普通用户 alice -> Emby Policy.IsDisabled=True 且立刻撤销 alice 的门户会话
    dis_res = asyncio.run(
        plugin.api_portal_admin_user_toggle(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-alice", "disabled": True})
        )
    )
    assert dis_res.status_code == 200
    assert emby_users["uid-alice"]["Policy"]["IsDisabled"] is True
    assert json.loads(dis_res.body)["data"]["sessions_revoked"] == 1
    assert asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=alice_hdr))).status_code == 401

    # 重新启用 alice
    en_res = asyncio.run(
        plugin.api_portal_admin_user_toggle(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-alice", "disabled": False})
        )
    )
    assert en_res.status_code == 200
    assert emby_users["uid-alice"]["Policy"]["IsDisabled"] is False

    # 5) 重置普通用户密码（两步：ResetPassword=True + NewPw）
    pw_res = asyncio.run(
        plugin.api_portal_admin_user_password(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-alice", "password": "newsecret88"})
        )
    )
    assert pw_res.status_code == 200
    assert len(password_calls) == 2
    assert password_calls[0] == ("uid-alice", {"Id": "uid-alice", "ResetPassword": True})
    assert password_calls[1][1]["NewPw"] == "newsecret88"

    # 6) 解绑微信并踢下线（保留 Emby 账号，移除 portal_mini_links 与新会话）
    alice_token2 = plugin._create_portal_session(
        "mini:alice123", store["emby_identities"]["mini:alice123"], "link-alice"
    )
    unlink_res = asyncio.run(
        plugin.api_portal_admin_user_unlink(
            _PortalRequest(
                "POST",
                headers=admin_hdr,
                body={"user_id": "uid-alice", "username": "alice", "openid": "mini:alice123"},
            )
        )
    )
    assert unlink_res.status_code == 200
    assert "mini:alice123" not in store["portal_mini_links"]
    assert "uid-alice" in emby_users
    assert asyncio.run(
        plugin.api_portal_me(_PortalRequest("GET", headers={"authorization": f"Bearer {alice_token2}"}))
    ).status_code == 401

    # 7) 删除普通用户 -> Emby 删除 + 清理 emby_identities
    del_res = asyncio.run(
        plugin.api_portal_admin_user_delete(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-alice"})
        )
    )
    assert del_res.status_code == 200
    assert "uid-alice" not in emby_users
    assert "mini:alice123" not in store["emby_identities"]

    # 8) 通过 portal_admin_openids 配置的管理员同样可以管理一次性邀请码
    create_inv = asyncio.run(
        plugin.api_portal_admin_invites_create(
            _PortalRequest("POST", headers=override_hdr, body={"count": 2})
        )
    )
    assert create_inv.status_code == 200
    created_codes = json.loads(create_inv.body)["data"]["codes"]
    assert len(created_codes) == 2

    list_inv = asyncio.run(plugin.api_portal_admin_invites(_PortalRequest("GET", headers=override_hdr)))
    assert list_inv.status_code == 200
    assert json.loads(list_inv.body)["data"]["stats"] == {"total": 2, "unused": 2, "used": 0}

    del_inv = asyncio.run(
        plugin.api_portal_admin_invites_delete(
            _PortalRequest("POST", headers=override_hdr, body={"code": created_codes[0]})
        )
    )
    assert del_inv.status_code == 200
    assert created_codes[0] not in store["emby_register_invites"]

def test_portal_media_unsubscribe_keeps_site_subscription_and_clears_mine(monkeypatch):
    """移出个人订阅时仅清除当前用户的个人订阅记录，保留 MoviePilot 全站订阅不变。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin = WechatSubscribe()
    store: Dict[str, Any] = {}
    monkeypatch.setattr(plugin, "get_data", lambda key: store.get(key))
    monkeypatch.setattr(plugin, "save_data", lambda key, val: store.__setitem__(key, val))
    plugin.init_plugin(
        {
            "enabled": True,
            "portal_enabled": True,
            "openids": "openid-u1",
        }
    )

    mp_subs: List[Dict[str, Any]] = []

    class _FakeSubChain:
        def add(self, **kwargs):
            for existing in mp_subs:
                if (
                    existing["media_id"] == str(kwargs.get("media_id") or "")
                    and existing["type"] == kwargs["mtype"].value
                    and existing.get("season") == kwargs.get("season")
                ):
                    return existing["id"], "订阅已存在"
            new_id = len(mp_subs) + 101
            mp_subs.append(
                {
                    "id": new_id,
                    "name": kwargs["title"],
                    "year": kwargs.get("year", ""),
                    "type": kwargs["mtype"].value,
                    "media_source": kwargs["media_source"].value,
                    "media_id": str(kwargs["media_id"]),
                    "season": kwargs.get("season"),
                }
            )
            return new_id, ""

    monkeypatch.setattr(plugin_module, "SubscribeChain", lambda: _FakeSubChain())
    monkeypatch.setattr(plugin_module, "list_subscriptions", lambda **kwargs: SimpleNamespace(items=list(mp_subs), total=len(mp_subs)))
    monkeypatch.setattr(plugin, "_fetch_mp_subscriptions_all", lambda max_items=500: list(mp_subs))

    token = plugin._create_portal_session(
        "openid-u1",
        {"openid": "openid-u1", "username": "alice", "server": "", "whitelist": True},
    )
    hdr = {"authorization": f"Bearer {token}"}

    movie_body = {
        "title": "林冲：风雪山神庙",
        "year": "2026",
        "type": "电影",
        "media_source": "themoviedb",
        "media_id": "556677",
    }

    # 1) 用户首次订阅 -> 进入全站与个人订阅
    sub_res = asyncio.run(
        plugin.api_portal_media_subscribe(_PortalRequest("POST", headers=hdr, body=movie_body))
    )
    assert sub_res.status_code == 200
    sub_data = json.loads(sub_res.body)["data"]
    assert sub_data["added"] is True
    assert sub_data["my_added"] is True

    mine1 = asyncio.run(
        plugin.api_portal_subscriptions(_PortalRequest("GET", headers=hdr, query={"scope": "mine"}))
    )
    assert json.loads(mine1.body)["data"]["total"] == 1

    # 2) 用户点击「已订阅」取消个人订阅 -> 移出个人列表，但全站订阅保留
    unsub_res = asyncio.run(
        plugin.api_portal_media_unsubscribe(_PortalRequest("POST", headers=hdr, body=movie_body))
    )
    assert unsub_res.status_code == 200
    unsub_data = json.loads(unsub_res.body)["data"]
    assert unsub_data["removed"] is True
    assert unsub_data["subscribed"] is True
    assert unsub_data["my_subscribed"] is False
    assert "全站追更保留" in unsub_data["message"]

    mine2 = asyncio.run(
        plugin.api_portal_subscriptions(_PortalRequest("GET", headers=hdr, query={"scope": "mine"}))
    )
    assert json.loads(mine2.body)["data"]["total"] == 0

    all2 = asyncio.run(
        plugin.api_portal_subscriptions(_PortalRequest("GET", headers=hdr, query={"scope": "all"}))
    )
    all2_items = json.loads(all2.body)["data"]["items"]
    assert len(all2_items) == 1
    assert all2_items[0]["media_id"] == "556677"
    assert all2_items[0]["my_subscribed"] is False

    # 3) 用户再次点击「加入我的订阅」-> 重新关联个人订阅
    rejoin = asyncio.run(
        plugin.api_portal_media_subscribe(_PortalRequest("POST", headers=hdr, body=movie_body))
    )
    rejoin_data = json.loads(rejoin.body)["data"]
    assert rejoin_data["exists"] is True
    assert rejoin_data["my_added"] is True
    assert rejoin_data["already_mine"] is False
    assert "已加入我的订阅" in rejoin_data["message"]

    mine3 = asyncio.run(
        plugin.api_portal_subscriptions(_PortalRequest("GET", headers=hdr, query={"scope": "mine"}))
    )
    assert json.loads(mine3.body)["data"]["total"] == 1

    # 4) 剧集按季取消个人订阅：取消第 2 季时保留第 1 季
    for sn in (1, 2):
        res = asyncio.run(
            plugin.api_portal_media_subscribe(
                _PortalRequest(
                    "POST",
                    headers=hdr,
                    body={
                        "title": "葬送的芙莉莲",
                        "year": "2023",
                        "type": "电视剧",
                        "media_source": "themoviedb",
                        "media_id": "209867",
                        "season": sn,
                    },
                )
            )
        )
        assert res.status_code == 200

    unsub_s2 = asyncio.run(
        plugin.api_portal_media_unsubscribe(
            _PortalRequest(
                "POST",
                headers=hdr,
                body={
                    "title": "葬送的芙莉莲",
                    "year": "2023",
                    "type": "电视剧",
                    "media_source": "themoviedb",
                    "media_id": "209867",
                    "season": 2,
                },
            )
        )
    )
    assert json.loads(unsub_s2.body)["data"]["removed"] is True
    assert json.loads(unsub_s2.body)["data"]["subscribed"] is True
    assert plugin._is_user_subscribed(
        "openid-u1", mtype="电视剧", media_source="themoviedb", media_id="209867", season=1
    ) is True
    assert plugin._is_user_subscribed(
        "openid-u1", mtype="电视剧", media_source="themoviedb", media_id="209867", season=2
    ) is False

def test_portal_admin_user_bind_openid_conflict_migration_and_clear(monkeypatch):
    """管理中心按公众号 OpenID 绑定、防冲突、迁移 mini: 直连关联、实时刷新会话与清除绑定。"""
    import app.plugins.wechatsubscribe as plugin_module

    plugin = WechatSubscribe()
    store: Dict[str, Any] = {}
    monkeypatch.setattr(plugin, "get_data", lambda key: store.get(key))
    monkeypatch.setattr(plugin, "save_data", lambda key, val: store.__setitem__(key, val))

    plugin.init_plugin(
        {
            "enabled": True,
            "portal_enabled": True,
            "mini_appid": "wx1",
            "emby_auto_authorize": False,
            "openids": "openid-admin,openid-bob-wl",
            "emby_register_server": "主 Emby",
        }
    )

    monkeypatch.setattr(
        plugin,
        "_portal_emby_auth_targets",
        lambda: [
            {
                "name": "主 Emby",
                "type": "emby",
                "host": "http://emby.local:8096",
                "apikey": "admin-key",
            }
        ],
    )

    emby_users: Dict[str, Dict[str, Any]] = {
        "uid-admin": {
            "Id": "uid-admin",
            "Name": "BossAdmin",
            "Policy": {"IsAdministrator": True, "IsDisabled": False},
        },
        "uid-bob": {
            "Id": "uid-bob",
            "Name": "bob",
            "PrimaryImageTag": "tag-bob",
            "Policy": {"IsAdministrator": False, "IsDisabled": False},
        },
        "uid-charlie": {
            "Id": "uid-charlie",
            "Name": "charlie",
            "Policy": {"IsAdministrator": False, "IsDisabled": False},
        },
        "uid-alice": {
            "Id": "uid-alice",
            "Name": "alice",
            "PrimaryImageTag": "tag-alice",
            "Policy": {"IsAdministrator": False, "IsDisabled": False},
        },
    }

    class _FakeResp:
        def __init__(self, status_code: int, payload: Any):
            self.status_code = status_code
            self._payload = payload

        def json(self):
            return self._payload

    class _FakeReq:
        def __init__(self, headers=None, **_kwargs):
            self.headers = headers or {}

        def get_res(self, url: str, **_kwargs):
            if url.rstrip("/").endswith("/emby/Users"):
                return _FakeResp(200, list(emby_users.values()))
            if "/emby/Users/" in url:
                uid = url.rsplit("/emby/Users/", 1)[1].split("/", 1)[0]
                if uid in emby_users:
                    return _FakeResp(200, emby_users[uid])
            return _FakeResp(404, {})

    monkeypatch.setattr(plugin_module, "RequestUtils", _FakeReq)

    store["emby_identities"] = {
        "openid-admin": {
            "openid": "openid-admin",
            "username": "BossAdmin",
            "server": "主 Emby",
            "emby_user_id": "uid-admin",
            "source": "manual",
        },
        "mini:alice123": {
            "openid": "mini:alice123",
            "username": "alice",
            "server": "主 Emby",
            "emby_user_id": "uid-alice",
            "source": "emby_register",
        },
    }
    store["portal_mini_links"] = {
        "openid-admin": {"appid": "wx1", "subject": "sub-admin", "id": "link-admin"},
        "mini:alice123": {"appid": "wx1", "subject": "sub-alice", "id": "link-alice"},
        "openid-bob-wl": {"appid": "wx1", "subject": "sub-bob", "id": "link-bob"},
    }
    store["user_subscriptions"] = {
        "mini:alice123": {
            "movie:themoviedb:999": {"key": "movie:themoviedb:999", "media_id": "999", "title": "TestMovie"}
        }
    }

    admin_token = plugin._create_portal_session(
        "openid-admin", store["emby_identities"]["openid-admin"], "link-admin"
    )
    bob_wl_token = plugin._create_portal_session(
        "openid-bob-wl",
        {"openid": "openid-bob-wl", "username": "已授权用户", "server": "", "whitelist": True},
        "link-bob",
    )
    admin_hdr = {"authorization": f"Bearer {admin_token}"}
    bob_hdr = {"authorization": f"Bearer {bob_wl_token}"}

    # 1) 非管理员被拒、绑定管理员被拒、非法 OpenID 被拒
    assert (
        asyncio.run(
            plugin.api_portal_admin_user_bind(
                _PortalRequest("POST", headers=bob_hdr, body={"user_id": "uid-bob", "openid": "oWx12345"})
            )
        ).status_code
        == 403
    )
    assert (
        asyncio.run(
            plugin.api_portal_admin_user_bind(
                _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-admin", "openid": "oWx12345"})
            )
        ).status_code
        == 403
    )
    assert (
        asyncio.run(
            plugin.api_portal_admin_user_bind(
                _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-bob", "openid": "mini:bad"})
            )
        ).status_code
        == 400
    )

    # 2) 将未绑定 Emby 用户 bob 直接绑定至已登录白名单的公众号 OpenID -> 立刻连通小程序微信并刷新会话
    bind_bob = asyncio.run(
        plugin.api_portal_admin_user_bind(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-bob", "openid": "openid-bob-wl"})
        )
    )
    assert bind_bob.status_code == 200
    bind_bob_data = json.loads(bind_bob.body)["data"]
    assert bind_bob_data["bound"] is True
    assert bind_bob_data["wechat_linked"] is True
    assert store["emby_identities"]["openid-bob-wl"]["source"] == "admin_bind"
    assert store["emby_identities"]["openid-bob-wl"]["emby_user_id"] == "uid-bob"
    # 即使关闭 emby_auto_authorize，管理员绑定的 OpenID 也具备公众号与门户权限
    assert plugin._is_allowed("openid-bob-wl") is True
    # 现有白名单会话刷新 /api/me 后立刻带出真实 Emby 用户名
    bob_me = asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=bob_hdr)))
    assert bob_me.status_code == 200
    assert json.loads(bob_me.body)["data"]["username"] == "bob"

    # 3) 冲突保护：试图把同一 OpenID 绑给 charlie 返回 409
    conflict = asyncio.run(
        plugin.api_portal_admin_user_bind(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-charlie", "openid": "openid-bob-wl"})
        )
    )
    assert conflict.status_code == 409

    # 4) 平滑迁移：将小程序直连注册的 alice (mini:alice123) 绑定至真实公众号 OpenID -> 迁移微信关联和个人订阅
    migrate = asyncio.run(
        plugin.api_portal_admin_user_bind(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-alice", "openid": "oWxAlice456"})
        )
    )
    assert migrate.status_code == 200
    migrate_data = json.loads(migrate.body)["data"]
    assert migrate_data["bound"] is True
    assert migrate_data["migrated_wechat"] is True
    assert migrate_data["wechat_linked"] is True
    assert "mini:alice123" not in store["emby_identities"]
    assert "oWxAlice456" in store["emby_identities"]
    assert "oWxAlice456" in store["portal_mini_links"]
    assert "mini:alice123" not in store["portal_mini_links"]
    assert "movie:themoviedb:999" in store["user_subscriptions"]["oWxAlice456"]
    assert plugin._is_allowed("oWxAlice456") is True

    # 5) 清除绑定：clear=True 同时移除 emby_identities、portal_mini_links 并踢下线
    clear_res = asyncio.run(
        plugin.api_portal_admin_user_bind(
            _PortalRequest("POST", headers=admin_hdr, body={"user_id": "uid-bob", "clear": True})
        )
    )
    assert clear_res.status_code == 200
    assert json.loads(clear_res.body)["data"]["cleared"] is True
    assert "openid-bob-wl" not in store["emby_identities"]
    assert "openid-bob-wl" not in store["portal_mini_links"]
    assert asyncio.run(plugin.api_portal_me(_PortalRequest("GET", headers=bob_hdr))).status_code == 401
