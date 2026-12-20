"""Validate desktop bootstrap assets."""
from pathlib import Path
from struct import pack
from zlib import compress, crc32

import pytest

from product.checks import desktop_assets


PAGE = b'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>App</title></head>
<body><main><h1>App</h1><p>Ready.</p></main></body></html>'''


def classify(path, data, mode="100644"):
    return desktop_assets.verify(Path("product/app") / path, data, mode)


def test_inert_markup_is_checked_on_the_committed_bytes():
    assert classify("bootstrap/index.html", PAGE) is None
    for text in (b'<script>run()</script>', b'<scrIPt type="module" src="m.js"></script>',
                 b'<body onload=run()>', b'<a href="javascript:run()">', b'<img src="//other">',
                 b'<iframe srcdoc="x">', b'<svg onload="run()"/>', b'<meta http-equiv="refresh">',
                 b'<body hidden><script>', b'<<script>', b'<!--', b'\0', b'<', b'\xff'):
        with pytest.raises(ValueError, match="app/bootstrap/index.html"):
            classify("bootstrap/index.html", PAGE.replace(b"Ready.", text))
    for mode in ("100755", "120000", "160000"):
        with pytest.raises(ValueError):
            classify("bootstrap/index.html", PAGE, mode)
    with pytest.raises(ValueError):
        classify("bootstrap/index.html", None)


def chunk(kind, data):
    return pack(">I", len(data)) + kind + data + pack(">I", crc32(kind + data))


def icon(kind, data):
    return pack(">4sI", kind, len(data) + 8) + data


def test_an_icon_must_be_a_bounded_container_of_pngs():
    png = (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', pack(">II5B", 1, 1, 8, 6, 0, 0, 0))
           + chunk(b'IDAT', compress(bytes(5))) + chunk(b'IEND', b''))
    item = icon(b'ic07', png)
    valid = icon(b'icns', item + icon(b'ic08', png))
    assert classify("icons/app.icns", valid) is None
    for content in (b'', b'run();', valid[:-1], valid + b'x', icon(b'icns', b'junk'),
                    icon(b'icns', item + b'x'), icon(b'icns', icon(b'code', png)),
                    icon(b'icns', item + b'ic08' + bytes(4)), icon(b'icns', item[:-1]),
                    *(icon(b'icns', icon(b'ic07', body)) for body in (
                        b'no PNG', png[:8], png[:8] + png[33:], png[:-12], png + b'run();',
                        png[:-1] + b'x', png[:8] + b'\xff' * 4 + png[12:],
                        png[:33] + png[-12:], png[:33] + chunk(b'\xff\xff\xff\xff', b'') + png[33:]))):
        with pytest.raises(ValueError):
            classify("icons/app.icns", content)
