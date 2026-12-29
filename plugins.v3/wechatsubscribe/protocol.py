"""微信公众号回调的纯协议工具：验签、XML 解析与构造、指令文本解析。

本模块只依赖标准库，便于单测与复用；不包含任何宿主服务调用。
"""

from __future__ import annotations

import hashlib
import hmac
import re
import time
import xml.etree.ElementTree as ET
from typing import Dict, Optional, Tuple

MAX_XML_BYTES = 64 * 1024
REPLY_MAX_BYTES = 1800

# 标题尾部的季数标记：第2季 / 第二季 / S02
_SEASON_SUFFIX_RE = re.compile(
    r"\s*(?:第\s*([0-9]{1,2}|[零一二两三四五六七八九十]{1,3})\s*季"
    r"|(?<![A-Za-z0-9])[Ss]\s*(\d{1,2}))\s*$"
)

# 编号选择：1 / 1 2 / 1 第二季 / 1 S2
_SELECTION_RE = re.compile(
    r"^\s*(\d{1,2})"
    r"(?:\s*(?:第\s*([0-9]{1,2}|[零一二两三四五六七八九十]{1,3})\s*季"
    r"|[Ss]\s*(\d{1,2}))"
    r"|\s+([0-9]{1,2}))?\s*$"
)

_SEARCH_COMMAND_RE = re.compile(r"^\s*(?:搜索|搜)\s*[:：]?\s*(.+?)\s*$")
_SUBSCRIBE_PREFIX_RE = re.compile(
    r"^\s*/(?:subscribe|sub)(?:\s+|$)", re.IGNORECASE
)
_SUBSCRIBE_WORD_PREFIX_RE = re.compile(
    r"^\s*(?:订阅|添加订阅|加订阅|想看|追剧)\s*[:：]?\s*"
)
_EMBY_COMMAND_RE = re.compile(
    r"^\s*/?(?:"
    r"注册\s*emby(?:\s*账号)?|"
    r"emby\s*注册(?:链接)?|"
    r"emby\s*邀请|"
    r"emby|"
    r"register|"
    r"注册"
    r")(?=$|[\s:：])\s*[:：]?\s*(.*)$",
    re.IGNORECASE,
)
_CN_DIGITS = {
    "零": 0,
    "一": 1,
    "二": 2,
    "两": 2,
    "三": 3,
    "四": 4,
    "五": 5,
    "六": 6,
    "七": 7,
    "八": 8,
    "九": 9,
}
_XML_ILLEGAL_RE = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f]")


def verify_signature(token: str, signature: str, timestamp: str, nonce: str) -> bool:
    """按微信公众号服务器配置的 Token 校验 SHA1 签名。"""
    if not token or not signature or not timestamp or not nonce:
        return False
    items = sorted([str(token), str(timestamp), str(nonce)])
    digest = hashlib.sha1("".join(items).encode("utf-8")).hexdigest()
    return hmac.compare_digest(digest, str(signature).strip().lower())


def parse_message_xml(raw: bytes) -> Dict[str, str]:
    """解析微信公众号 POST 的明文 XML，拒绝 DTD 与超大报文。"""
    if not raw:
        raise ValueError("empty body")
    if len(raw) > MAX_XML_BYTES:
        raise ValueError("body too large")
    upper = raw.upper()
    if b"<!DOCTYPE" in upper or b"<!ENTITY" in upper:
        raise ValueError("dtd not allowed")
    try:
        root = ET.fromstring(raw)
    except ET.ParseError as err:
        raise ValueError("invalid xml") from err
    if root.tag != "xml":
        raise ValueError("invalid root")
    message: Dict[str, str] = {}
    for child in list(root):
        if isinstance(child.tag, str):
            message[child.tag] = (child.text or "").strip()
    return message


def _cdata(value: object) -> str:
    """生成安全的 CDATA 片段，避免内容提前闭合与非法控制字符。"""
    text = _XML_ILLEGAL_RE.sub("", str(value or ""))
    return "<![CDATA[" + text.replace("]]>", "]]]]><![CDATA[>") + "]]>"


def build_text_reply(
    to_openid: str,
    from_official: str,
    content: str,
    now: Optional[int] = None,
) -> str:
    """构造被动回复文本消息 XML。

    收到的消息里 ``FromUserName`` 是粉丝 OpenID、``ToUserName`` 是公众号；
    回复时两者需要互换。
    """
    create_time = int(now if now is not None else time.time())
    return (
        "<xml>"
        f"<ToUserName>{_cdata(to_openid)}</ToUserName>"
        f"<FromUserName>{_cdata(from_official)}</FromUserName>"
        f"<CreateTime>{create_time}</CreateTime>"
        f"<MsgType>{_cdata('text')}</MsgType>"
        f"<Content>{_cdata(content)}</Content>"
        "</xml>"
    )


def truncate_utf8(text: str, limit_bytes: int = REPLY_MAX_BYTES) -> str:
    """按 UTF-8 字节数截断被动回复内容，避免超过微信消息长度限制。"""
    value = str(text or "")
    encoded = value.encode("utf-8")
    if len(encoded) <= limit_bytes:
        return value
    ellipsis = "…"
    budget = max(0, limit_bytes - len(ellipsis.encode("utf-8")))
    clipped = encoded[:budget].decode("utf-8", errors="ignore")
    return clipped + ellipsis


def parse_positive_int(value: str) -> Optional[int]:
    """解析 1-99 的阿拉伯数字或常用中文数字，非法值返回 None。"""
    text = str(value or "").strip()
    if not text:
        return None
    if text.isdigit():
        number = int(text)
    else:
        if any(ch not in _CN_DIGITS and ch != "十" for ch in text):
            return None
        if "十" not in text:
            if len(text) != 1:
                return None
            number = _CN_DIGITS.get(text, -1)
        else:
            tens_part, _, ones_part = text.partition("十")
            if "十" in ones_part:
                return None
            if tens_part == "":
                tens = 1
            elif len(tens_part) == 1:
                tens = _CN_DIGITS.get(tens_part)
            else:
                tens = None
            if ones_part == "":
                ones = 0
            elif len(ones_part) == 1:
                ones = _CN_DIGITS.get(ones_part)
            else:
                ones = None
            if tens is None or ones is None:
                return None
            number = tens * 10 + ones
    if number < 1 or number > 99:
        return None
    return number


def split_title_and_season(text: str) -> Tuple[str, Optional[int]]:
    """去掉订阅意图前缀与标题尾部季数，返回片名与可选季号。"""
    content = str(text or "").strip()
    match = _SUBSCRIBE_PREFIX_RE.match(content)
    if match:
        content = content[match.end():].strip()
    else:
        match = _SUBSCRIBE_WORD_PREFIX_RE.match(content)
        if match:
            content = content[match.end():].strip()
    season: Optional[int] = None
    season_match = _SEASON_SUFFIX_RE.search(content)
    if season_match:
        raw_season = season_match.group(1) or season_match.group(2) or ""
        season = parse_positive_int(raw_season)
        if season is not None:
            content = content[:season_match.start()].strip()
    return content, season


def parse_search_command(text: str) -> Optional[Tuple[str, Optional[int]]]:
    """解析 ``搜 片名`` / ``搜索 片名`` 搜索指令，返回片名与可选季号。"""
    match = _SEARCH_COMMAND_RE.match(str(text or "").strip())
    if not match:
        return None
    query = match.group(1).strip()
    if not query:
        return None
    title, season = split_title_and_season(query)
    if not title:
        return None
    return title, season


def parse_emby_command(text: str) -> Optional[str]:
    """识别 Emby 注册命令，返回命令后附带的认证码（可能为空）。"""
    match = _EMBY_COMMAND_RE.match(str(text or "").strip())
    if not match:
        return None
    return match.group(1).strip()


def parse_selection(text: str) -> Optional[Tuple[int, Optional[int]]]:
    """解析候选编号选择文本，返回 ``(编号, 可选季号)``。

    纯数字标题如 ``1917`` 不会被当作编号选择。
    """
    match = _SELECTION_RE.match(str(text or ""))
    if not match:
        return None
    index = int(match.group(1))
    if index < 1:
        return None
    raw_season = match.group(2) or match.group(3) or match.group(4)
    if raw_season is None:
        return index, None
    season = parse_positive_int(raw_season)
    if season is None:
        return None
    return index, season
