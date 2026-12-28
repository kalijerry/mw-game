"""Skin tiles of the warden boss: layered ivory armour, indigo body, gold edge,
crystal blade and a glowing core. `skin` paints the same patterns over other ramps, for this and other creatures. The client crops each face from the top-left
corner by its real size, so every tile is a pattern that reads from there."""
from pack_canvas import Canvas
from pack_palette import ramp

_PLATE = ramp("#6b6574", "#978f99", "#c3bcb6", "#dcd5c6", "#f2ecdc")
_BODY = ramp("#17142e", "#221f42", "#2e2a57", "#3d3972", "#534e90")
_GOLD = ramp("#5e3f16", "#93671f", "#c79632", "#e8c255", "#fae596")
_DEEP = ramp("#0b0a16", "#141226", "#1e1b36", "#2a2648", "#38335c")
_BLADE = ramp("#10495c", "#176e86", "#2398ac", "#48c0c8", "#a2ebe4")
_CORE = ramp("#2fbcd6", "#4fdbe8", "#8cf1f4", "#c4fbfb", "#f0ffff")


def skin(plate, body, gold, deep, blade, core):
    """Six painters over the given ramps, in the order of the client's tile slots."""
    def _lamellae(c, tones, seam):
        """Overlapping bands four texels high: lit lip, face, shadowed foot."""
        c.rect(0, 0, 16, 16, tones[2])
        for row, y in enumerate(range(0, 16, 4)):
            c.rect(0, y, 16, y + 1, tones[3])
            c.rect(0, y + 3, 16, y + 4, tones[1])
            for x in range(6 if row % 2 else 14, 16 if not row % 2 else 7, 16):
                c.rect(x, y + 1, x + 1, y + 3, tones[seam])

    def _plate(c):
        _lamellae(c, plate, 1)
        c.rect(0, 0, 16, 1, plate[4])
        c.rect(0, 0, 1, 16, plate[3])

    def _body(c):
        _lamellae(c, body, 0)

    def _gold(c):
        c.rect(0, 0, 16, 16, gold[2])
        for y in range(0, 16, 5):
            c.rect(0, y, 16, y + 1, gold[3])
            c.rect(0, y + 4, 16, y + 5, gold[1])
        c.rect(0, 0, 16, 1, gold[4])
        c.rect(0, 0, 1, 16, gold[3])

    def _deep(c):
        _lamellae(c, deep, 0)

    def _blade(c):
        # A bright spine down the length with facets falling away on both sides.
        c.rect(0, 0, 16, 16, blade[2])
        c.rect(0, 0, 2, 16, blade[4])
        c.rect(2, 0, 4, 16, blade[3])
        c.rect(8, 0, 16, 16, blade[1])
        for y in range(3, 16, 6):
            c.rect(4, y, 8, y + 1, blade[3])
            c.rect(8, y + 1, 12, y + 2, blade[2])

    def _core(c):
        c.rect(0, 0, 16, 16, core[1])
        c.rect(1, 1, 7, 7, core[2])
        c.rect(2, 2, 5, 5, core[3])
        c.rect(2, 2, 3, 3, core[4])
        for k in range(9, 16, 3):
            c.rect(k, 0, k + 1, 16, core[2])

    return [_plate, _body, _gold, _deep, _blade, _core]


def draw(prefix, slots, painters, size):
    """Tiles named `creature_<prefix>_<slot>`, drawn natively at `size`."""
    out = {}
    for slot, paint in zip(slots, painters):
        canvas = Canvas(size)
        paint(canvas)
        out[f"creature_{prefix}_{slot}"] = canvas.image()
    return out


def warden_tiles(size):
    """The six warden tiles by name, drawn natively at `size`."""
    painters = skin(_PLATE, _BODY, _GOLD, _DEEP, _BLADE, _CORE)
    return draw("warden", ("plate", "body", "gold", "deep", "blade", "core"), painters, size)
