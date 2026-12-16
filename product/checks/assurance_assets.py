"""Distinguish inert desktop assets from unmeasured executable source."""
import re
from struct import unpack_from
from zlib import crc32


# Why: A permissive HTML parser can recover malformed input differently from WebKit.
_MARKUP = re.compile(
    r'<!doctype html>|<html lang="en">|<meta charset="utf-8" ?/?>|'
    r'</?(?:head|body|title|main|h1|p)>|</html>'
)
_ICONS = {b"icp4", b"icp5", b"icp6", b"ic07", b"ic08", b"ic09",
          b"ic10", b"ic11", b"ic12", b"ic13", b"ic14"}


def static_html(data):
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        return False
    if "\0" in text or not text.startswith("<!doctype html>"):
        return False
    offset = 0
    while (start := text.find("<", offset)) >= 0:
        tag = _MARKUP.match(text, start)
        if tag is None:
            return False
        offset = tag.end()
    return True


def png(data):
    if not data.startswith(b"\x89PNG\r\n\x1a\n"):
        return False
    offset = 8
    has_pixels = False
    while offset + 12 <= len(data):
        size, kind = unpack_from(">I4s", data, offset)
        end = offset + size + 12
        if end > len(data) or not kind.isalpha() or (offset == 8 and (kind != b"IHDR" or size != 13)):
            return False
        if crc32(data[offset + 4:end - 4]) != unpack_from(">I", data, end - 4)[0]:
            return False
        if kind == b"IDAT" and size:
            has_pixels = True
        if kind == b"IEND":
            return has_pixels and size == 0 and end == len(data)
        offset = end
    return False


def packaged_icon(data):
    if len(data) <= 8 or unpack_from(">4sI", data) != (b"icns", len(data)):
        return False
    offset = 8
    while offset + 8 <= len(data):
        kind, size = unpack_from(">4sI", data, offset)
        if kind not in _ICONS or size <= 8 or offset + size > len(data):
            return False
        if not png(data[offset + 8:offset + size]):
            return False
        offset += size
    return offset == len(data)


def verify(path, data, mode):
    check = {".html": static_html, ".icns": packaged_icon}[path.suffix]
    if mode != "100644" or data is None or not check(data):
        raise ValueError(f"unsupported or executable desktop asset {path}")
