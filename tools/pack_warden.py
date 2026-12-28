"""Skin tiles of the warden boss: layered ivory armour, indigo body, gold edge,
crystal blade and a glowing core. The client crops each face from the top-left
corner by its real size, so every tile is a pattern that reads from there."""
from pack_canvas import Canvas
from pack_palette import ramp

_PLATE = ramp("#6b6574", "#978f99", "#c3bcb6", "#dcd5c6", "#f2ecdc")
_BODY = ramp("#17142e", "#221f42", "#2e2a57", "#3d3972", "#534e90")
_GOLD = ramp("#5e3f16", "#93671f", "#c79632", "#e8c255", "#fae596")
_DEEP = ramp("#0b0a16", "#141226", "#1e1b36", "#2a2648", "#38335c")
_BLADE = ramp("#10495c", "#176e86", "#2398ac", "#48c0c8", "#a2ebe4")
_CORE = ramp("#2fbcd6", "#4fdbe8", "#8cf1f4", "#c4fbfb", "#f0ffff")


def _lamellae(c, tones, seam):
    """Overlapping bands four texels high: lit lip, face, shadowed foot."""
    c.rect(0, 0, 16, 16, tones[2])
    for row, y in enumerate(range(0, 16, 4)):
        c.rect(0, y, 16, y + 1, tones[3])
        c.rect(0, y + 3, 16, y + 4, tones[1])
        for x in range(6 if row % 2 else 14, 16 if not row % 2 else 7, 16):
            c.rect(x, y + 1, x + 1, y + 3, tones[seam])


def _plate(c):
    _lamellae(c, _PLATE, 1)
    c.rect(0, 0, 16, 1, _PLATE[4])
    c.rect(0, 0, 1, 16, _PLATE[3])


def _body(c):
    _lamellae(c, _BODY, 0)


def _gold(c):
    c.rect(0, 0, 16, 16, _GOLD[2])
    for y in range(0, 16, 5):
        c.rect(0, y, 16, y + 1, _GOLD[3])
        c.rect(0, y + 4, 16, y + 5, _GOLD[1])
    c.rect(0, 0, 16, 1, _GOLD[4])
    c.rect(0, 0, 1, 16, _GOLD[3])


def _deep(c):
    _lamellae(c, _DEEP, 0)


def _blade(c):
    # A bright spine down the length with facets falling away on both sides.
    c.rect(0, 0, 16, 16, _BLADE[2])
    c.rect(0, 0, 2, 16, _BLADE[4])
    c.rect(2, 0, 4, 16, _BLADE[3])
    c.rect(8, 0, 16, 16, _BLADE[1])
    for y in range(3, 16, 6):
        c.rect(4, y, 8, y + 1, _BLADE[3])
        c.rect(8, y + 1, 12, y + 2, _BLADE[2])


def _core(c):
    c.rect(0, 0, 16, 16, _CORE[1])
    c.rect(1, 1, 7, 7, _CORE[2])
    c.rect(2, 2, 5, 5, _CORE[3])
    c.rect(2, 2, 3, 3, _CORE[4])
    for k in range(9, 16, 3):
        c.rect(k, 0, k + 1, 16, _CORE[2])


_TILES = {"plate": _plate, "body": _body, "gold": _gold, "deep": _deep,
          "blade": _blade, "core": _core}


def warden_tiles(size):
    """The six warden tiles by name, drawn natively at `size`."""
    out = {}
    for slot, paint in _TILES.items():
        canvas = Canvas(size)
        paint(canvas)
        out[f"creature_warden_{slot}"] = canvas.image()
    return out
