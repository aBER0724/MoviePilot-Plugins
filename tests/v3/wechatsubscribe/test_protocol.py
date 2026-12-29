"""公众号回调纯协议工具的单元测试。"""

import hashlib

import pytest

from app.plugins.wechatsubscribe.protocol import (
    build_text_reply,
    parse_emby_command,
    parse_message_xml,
    parse_search_command,
    parse_selection,
    split_title_and_season,
    truncate_utf8,
    verify_signature,
)


def test_verify_signature_matches_wechat_sha1() -> None:
    """按微信规则排序拼接 token、timestamp、nonce 后计算 SHA1。"""
    token, timestamp, nonce = "test-token", "1700000000", "nonce123"
    signature = hashlib.sha1(
        "".join(sorted([token, timestamp, nonce])).encode("utf-8")
    ).hexdigest()
    assert verify_signature(token, signature, timestamp, nonce) is True
    assert verify_signature(token, signature.upper(), timestamp, nonce) is True
    assert verify_signature(token, "bad-signature", timestamp, nonce) is False
    assert verify_signature("", signature, timestamp, nonce) is False


def test_parse_message_xml_extracts_text_message() -> None:
    """解析常见文本消息字段。"""
    raw = (
        "<xml>"
        "<ToUserName><![CDATA[gh_official]]></ToUserName>"
        "<FromUserName><![CDATA[openid-1]]></FromUserName>"
        "<CreateTime>1700000000</CreateTime>"
        "<MsgType><![CDATA[text]]></MsgType>"
        "<Content><![CDATA[三体 第二季]]></Content>"
        "<MsgId>123456789</MsgId>"
        "</xml>"
    ).encode("utf-8")
    message = parse_message_xml(raw)
    assert message["FromUserName"] == "openid-1"
    assert message["Content"] == "三体 第二季"
    assert message["MsgId"] == "123456789"


@pytest.mark.parametrize("raw", [
    b"",
    b"<not-xml>",
    b"<root></root>",
    b"<!DOCTYPE xml><xml></xml>",
    b"<!ENTITY xxe SYSTEM 'file:///etc/passwd'><xml></xml>",
    b"<xml>" + b"x" * (64 * 1024 + 1) + b"</xml>",
])
def test_parse_message_xml_rejects_invalid_payload(raw: bytes) -> None:
    """拒绝空报文、错误根节点、DTD 与超大报文。"""
    with pytest.raises(ValueError):
        parse_message_xml(raw)


def test_build_text_reply_swaps_users_and_escapes_cdata() -> None:
    """回复 XML 需要交换收发方，并安全转义 CDATA 结束标记。"""
    xml = build_text_reply(
        to_openid="openid-1",
        from_official="gh_official",
        content="看这里 ]]> 结束",
        now=1700000000,
    )
    assert "<ToUserName><![CDATA[openid-1]]></ToUserName>" in xml
    assert "<FromUserName><![CDATA[gh_official]]></FromUserName>" in xml
    assert "<CreateTime>1700000000</CreateTime>" in xml
    assert "]]]]><![CDATA[>" in xml
    assert "<Content><![CDATA[看这里 " in xml


def test_truncate_utf8_keeps_limit() -> None:
    """按 UTF-8 字节截断且不切坏多字节字符。"""
    text = "中" * 1000
    clipped = truncate_utf8(text, 100)
    assert len(clipped.encode("utf-8")) <= 100
    assert clipped.endswith("…")
    assert truncate_utf8("短文本", 100) == "短文本"


@pytest.mark.parametrize("text, expected", [
    ("三体", ("三体", None)),
    ("订阅 三体", ("三体", None)),
    ("订阅：三体", ("三体", None)),
    ("/sub 三体", ("三体", None)),
    ("三体 第二季", ("三体", 2)),
    ("三体 S2", ("三体", 2)),
    ("三体 第十季", ("三体", 10)),
    ("三体 第十二季", ("三体", 12)),
    ("流浪地球2", ("流浪地球2", None)),
    ("1917", ("1917", None)),
    ("  ", ("", None)),
])
def test_split_title_and_season(text: str, expected: tuple) -> None:
    """解析订阅前缀与标题尾部季数，纯数字年份标题保持不变。"""
    title, season = split_title_and_season(text)
    assert (title, season) == expected


@pytest.mark.parametrize("text, expected", [
    ("搜 三体", ("三体", None)),
    ("搜三体 第二季", ("三体", 2)),
    ("搜索 三体 S2", ("三体", 2)),
    ("搜索：三体 第十季", ("三体", 10)),
    ("搜 1917", ("1917", None)),
    ("三体", None),
    ("你好呀", None),
    ("搜", None),
    ("搜   ", None),
    ("订阅 三体", None),
])
def test_parse_search_command(text: str, expected: object) -> None:
    """只有带「搜 / 搜索」前缀的文字才被解析为搜索指令。"""
    assert parse_search_command(text) == expected


@pytest.mark.parametrize("text, expected", [
    ("1", (1, None)),
    (" 2 ", (2, None)),
    ("1 2", (1, 2)),
    ("1 第二季", (1, 2)),
    ("1 S3", (1, 3)),
    ("12 第十季", (12, 10)),
    ("1 第0季", None),
    ("0", None),
    ("1917", None),
    ("2 abc", None),
    ("", None),
])
def test_parse_selection(text: str, expected: tuple | None) -> None:
    """编号选择支持可选季数，不把年份或非法季号误判为选择。"""
    assert parse_selection(text) == expected


@pytest.mark.parametrize("text, expected", [
    ("/emby", ""),
    ("/emby REG123", "REG123"),
    ("注册", ""),
    ("注册 REG123", "REG123"),
    ("注册：REG123", "REG123"),
    ("注册 Emby", ""),
    ("注册 Emby REG123", "REG123"),
    ("Emby 注册", ""),
    ("/emby注册", ""),
    ("/emby注册 REG123", "REG123"),
    ("/注册", ""),
    ("/注册：REG123", "REG123"),
    ("/emby 注册 REG123", "REG123"),
    ("emby注册链接 CODE", "CODE"),
    ("/register CODE", "CODE"),
    ("注册码 REG123", None),
    ("embyfoo", None),
    ("三体", None),
    ("", None),
])
def test_parse_emby_command(text: str, expected: str | None) -> None:
    """识别 Emby 注册命令及附带的认证码，不误伤普通标题。"""
    assert parse_emby_command(text) == expected
