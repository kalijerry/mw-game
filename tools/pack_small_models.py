"""Small blocks that used to show as full machine shells: saplings, carpets, buttons, levers, plates.

Saplings are crossed planes, the rest are boxes in 1/16 units. Mirrors `mw_mod_blocks::small::SMALL`;
none of them collides. Final art is the art owner's: replace textures, keep the geometry.
"""
from pack_canvas import Canvas

CARPETS = {
    "white": (222, 222, 216), "black": (44, 42, 48), "red": (168, 52, 46), "orange": (214, 122, 40),
    "yellow": (222, 190, 60), "green": (86, 138, 58), "blue": (58, 96, 176), "purple": (128, 74, 164),
}
# Leaf colors (dark, light) of each sapling; the pine grows as a cone.
SAPLINGS = {
    "oak": ((52, 104, 40), (92, 150, 58)), "birch": ((96, 140, 54), (156, 188, 86)),
    "pine": ((30, 78, 56), (56, 116, 78)), "steam": ((38, 110, 100), (88, 170, 150)),
}
TRUNK = (110, 78, 46, 255)


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def entry(boxes, tex):
    return {"feature": "factory", "model": "faces", "render": "cutout", "faces": {"all": tex},
            "parts": {"boxes": boxes}}


def lever(tip):
    return entry([box([5, 0, 4], [11, 2, 12], "stone"), box([7, 2, 7], [9, 9, 9], "planks"),
                  box([6.5, 9, 6.5], [9.5, 11, 9.5], tip)], "stone")


def small_models():
    """Entries without the base: prefix."""
    out = {f"sapling_{k}": {"model": "cross", "render": "cutout", "texture": f"sapling_{k}"} for k in SAPLINGS}
    for color in CARPETS:
        tex = f"carpet_{color}"
        out[tex] = entry([box([0, 0, 0], [16, 1, 16], tex)], tex)
    for key, tex in (("pressure_plate_wood", "planks"), ("pressure_plate_steel", "plate")):
        out[key] = entry([box([1, 0, 1], [15, 1, 15], tex)], tex)
    out["button"] = entry([box([5, 0, 6], [11, 2, 10], "planks")], "planks")
    out["lever"] = lever("planks")
    out["wireless_lever"] = lever("glass")
    return out


def carpet_tile(rgb, size):
    """A woven tile: alternating threads and a darker hem."""
    c = Canvas(size, rgb + (255,))
    for y in range(16):
        for x in range(16):
            edge = x in (0, 15) or y in (0, 15)
            shade = -34 if edge else (12 if (x // 2 + y // 2) % 2 else -8)
            c.pixel(x, y, tuple(max(0, min(255, v + shade)) for v in rgb) + (255,))
    return c.img.resize((size, size))


def sapling_tile(kind, size):
    dark, light = (rgb + (255,) for rgb in SAPLINGS[kind])
    c = Canvas(size)
    c.rect(7, 9, 9, 16, TRUNK)
    if kind == "pine":
        for top, half in ((2, 2), (5, 3), (8, 4)):
            c.rect(8 - half, top + 2, 8 + half, top + 4, dark)
            c.rect(8 - half + 1, top, 8 + half - 1, top + 2, light)
    else:
        c.rect(5, 3, 11, 10, dark)
        c.rect(4, 5, 12, 8, dark)
        for x, y in ((6, 4), (9, 3), (5, 6), (8, 6), (10, 7)):
            c.rect(x, y, x + 2, y + 1, light)
    return c.img.resize((size, size))


def small_tiles(size):
    out = {f"carpet_{k}": carpet_tile(rgb, size) for k, rgb in CARPETS.items()}
    out.update({f"sapling_{k}": sapling_tile(k, size) for k in SAPLINGS})
    return out
