"""Looks of the shared factory shell blocks used by every large hall: pale concrete wall panel, dark
flat roof, ribbon window, steel column and roof truss. Calm, large-scale tiles so that walls hundreds of
blocks long read as one surface. Output is deterministic."""
from pack_canvas import Canvas

WALL = ((150, 154, 156), (178, 182, 183), (196, 200, 200), (210, 213, 212))
ROOF = ((34, 37, 42), (46, 50, 56), (58, 63, 70), (72, 78, 86))
FRAME = ((40, 46, 54), (66, 74, 84), (96, 106, 116))
PANE = ((52, 96, 128), (96, 150, 180), (166, 208, 224))
STEEL = ((62, 68, 76), (96, 104, 112), (132, 140, 148), (164, 171, 176))
CLEAR = (0, 0, 0, 0)


def wall(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, WALL[2])
    c.rect(0, 0, 16, 1, WALL[3])
    c.rect(0, 15, 16, 16, WALL[0])
    c.rect(15, 0, 16, 16, WALL[1])
    for x, y in ((2, 2), (13, 2), (2, 13), (13, 13)):
        c.rect(x, y, x + 1, y + 1, WALL[0])
    return c


def roof(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, ROOF[2])
    for x in (3, 11):
        c.rect(x, 0, x + 1, 16, ROOF[3])
        c.rect(x + 1, 0, x + 2, 16, ROOF[1])
    c.rect(0, 15, 16, 16, ROOF[0])
    return c


def ribbon(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, FRAME[1])
    c.rect(0, 0, 16, 2, FRAME[2])
    c.rect(0, 14, 16, 16, FRAME[0])
    c.rect(0, 3, 15, 13, PANE[1])
    c.rect(0, 3, 15, 6, PANE[2])
    c.rect(0, 11, 15, 13, PANE[0])
    return c


def column(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, STEEL[1])
    c.rect(0, 0, 3, 16, STEEL[3])
    c.rect(3, 0, 4, 16, STEEL[0])
    c.rect(12, 0, 13, 16, STEEL[0])
    c.rect(13, 0, 16, 16, STEEL[2])
    for y in (3, 11):
        c.rect(7, y, 9, y + 2, STEEL[3])
    return c


def truss(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, CLEAR)
    for y in (0, 13):
        c.rect(0, y, 16, y + 3, STEEL[2])
        c.rect(0, y + 2, 16, y + 3, STEEL[0])
    for x in range(10):
        c.rect(x + 1, x + 3, x + 3, x + 4, STEEL[1])
        c.rect(13 - x, x + 3, 15 - x, x + 4, STEEL[1])
    return c


# key -> (painter, render mode or None). Keys match the shard entries.
FACTORY_SHELL = {"plant_wall": (wall, None), "plant_roof": (roof, None),
                 "plant_window_band": (ribbon, None), "plant_column": (column, None),
                 "plant_truss": (truss, "cutout")}


def factory_tiles(size=16):
    """Texture name -> image."""
    return {f"factory_{key}": paint(size).image() for key, (paint, _) in FACTORY_SHELL.items()}


def factory_entry(key):
    """blocks.json entry of a factory shell block, or None for other keys."""
    if key not in FACTORY_SHELL:
        return None
    entry = {"model": "faces", "faces": {"all": f"factory_{key}"}}
    if FACTORY_SHELL[key][1]:
        entry["render"] = FACTORY_SHELL[key][1]
    return entry
