"""Small blocks that used to show as full machine shells: saplings, carpets, buttons, levers, plates.

The wooden plate, button and lever are signal parts, see `pack_signal_blocks`.
Saplings are crossed planes, the rest are boxes in 1/16 units. Mirrors `mw_mod_blocks::small::SMALL`;
none of them collides. Final art is the art owner's: replace textures, keep the geometry.
"""
from pack_canvas import Canvas

CARPETS = (
    "white", "black", "red", "orange", "yellow", "green", "blue", "purple",
    "light_gray", "gray", "brown", "lime", "cyan", "light_blue", "magenta", "pink",
)
# Leaf colors (dark, light) of each sapling; the pine grows as a cone.
SAPLINGS = {
    "oak": ((52, 104, 40), (92, 150, 58)), "birch": ((96, 140, 54), (156, 188, 86)),
    "pine": ((30, 78, 56), (56, 116, 78)), "steam": ((38, 110, 100), (88, 170, 150)),
    "resin": ((120, 112, 36), (184, 164, 62)),
    "nut": ((92, 104, 40), (148, 156, 66)), "citrus": ((40, 112, 44), (148, 176, 52)),
    "maple": ((150, 60, 30), (220, 120, 44)), "giant": ((28, 72, 40), (66, 118, 58)),
    "fruit": ((58, 116, 46), (196, 66, 80)), "frost": ((90, 130, 140), (182, 214, 216)),
    "palm": ((74, 128, 40), (164, 188, 62)),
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


def hoppers():
    """Base block: a bowl, a throat and a spout toward where it pushes. Not a factory entry."""
    spouts = {"hopper": ([6, 4, 0], [10, 8, 4]), "hopper_east": ([12, 4, 6], [16, 8, 10]),
              "hopper_south": ([6, 4, 12], [10, 8, 16]), "hopper_west": ([0, 4, 6], [4, 8, 10]),
              "hopper_floor": ([6, 0, 6], [10, 4, 10])}
    bowl = [box([0, 10, 0], [16, 16, 16], "rig_steel"), box([4, 4, 4], [12, 10, 12], "rig_cast")]
    return {key: {"model": "faces", "render": "cutout", "faces": {"all": "rig_steel"},
                  "parts": {"boxes": bowl + [box(lo, hi, "rig_brass")]}}
            for key, (lo, hi) in spouts.items()}


def small_models():
    """Entries without the base: prefix."""
    out = {f"sapling_{k}": {"model": "cross", "render": "cutout", "texture": f"sapling_{k}"} for k in SAPLINGS}
    for color in CARPETS:
        tex = f"carpet_{color}"
        out[tex] = entry([box([0, 0, 0], [16, 1, 16], tex)], tex)
        out[tex]["soaks"] = "cloth"
        del out[tex]["feature"]  # carpets are part of the survival base
    out["pressure_plate_steel"] = entry([box([1, 0, 1], [15, 1, 15], "plate")], "plate")
    out["wireless_lever"] = lever("glass")
    out.update(hoppers())
    # A shaft carries rotation straight through, so it is a brass hub with an arm to
    # each neighbour in line (`mw_world::STRAIGHT_GROUP`); a gearbox is a banded box.
    out["drive_shaft"] = entry([], "shaft_rod")
    out["drive_shaft"]["parts"] = {
        "core": [box([5, 5, 5], [11, 11, 11], "rig_brass")],
        "arm": [box([11, 6, 6], [16, 10, 10], "shaft_rod"), box([15, 5, 5], [16, 11, 11], "rig_cast")]}
    out["gearbox"] = entry([box([2, 2, 2], [14, 14, 14], "rig_timber"), box([0, 5, 5], [16, 11, 11], "rig_brass"),
                            box([5, 0, 5], [11, 16, 11], "rig_brass"), box([5, 5, 0], [11, 11, 16], "rig_brass")],
                           "rig_brass")
    # The auto crafter is a base block too: a bench top on a metal body.
    out["crafter"] = {"model": "faces", "faces": {"up": "workbench_top", "down": "plate", "side": "plate"}}
    return out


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
    """Sapling tiles; carpets use the woven tiles of `pack_tech_blocks`."""
    return {f"sapling_{k}": sapling_tile(k, size) for k in SAPLINGS}
