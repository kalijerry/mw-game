"""导出时内嵌的方块材质：默认材质包里有的用真贴图，没有的给一块纯色。只用标准库。"""
import base64
import hashlib
import json
import struct
import zlib
from pathlib import Path

PACK = Path(__file__).resolve().parent.parent / "assets/packs/default"
FACES = ("north", "south", "east", "west", "up", "down")


def _swatch(key):
    """按键名定颜色的 16×16 色块，外圈深一些好分清格子。"""
    colour = [60 + b % 160 for b in hashlib.sha256(key.encode()).digest()[:3]]
    rows = b""
    for y in range(16):
        rows += b"\0"
        for x in range(16):
            edge = x in (0, 15) or y in (0, 15)
            rows += bytes(c * 2 // 3 if edge else c for c in colour)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", 16, 16, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


def blocks():
    found = json.loads((PACK / "blocks.json").read_text("utf-8"))["blocks"]
    for extra in sorted(PACK.glob("blocks/*.json")):
        found.update(json.loads(extra.read_text("utf-8")))
    return found


def textures(key, known):
    """`{贴图名: data 地址}` 和每个面用的贴图名。顶面、底面不同的方块多带 `键#up` 之类。"""
    faces = (known.get(f"base:{key}") or known.get(key) or {}).get("faces", {})
    pictures, used = {}, {}
    for face in FACES:
        side = faces.get("side") if face not in ("up", "down") else None
        source = faces.get(face) or side or faces.get("all")
        png = PACK / "textures/block" / f"{source}.png"
        data = png.read_bytes() if source and png.exists() else None
        name = key if data is None else next((n for n, d in pictures.items() if d == data), None)
        if name is None:
            name = f"{key}#{face}" if pictures else key
        pictures[name] = data or _swatch(key)
        used[face] = name
    return {n: "data:image/png;base64," + base64.b64encode(d).decode() for n, d in pictures.items()}, used
