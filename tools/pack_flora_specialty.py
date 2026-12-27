"""The cutout plants of the biome specialties: five silhouettes, one colour each."""
from pack_palette import ramp
from pack_plants import Cutout, ellipse

PLANTS = [
    ("resin_knot", "bulb", "#a86a28"),
    ("saltbush", "tuft", "#9aa878"),
    ("blue_flax", "spike", "#5a7ac8"),
    ("heather", "tuft", "#9a5a9a"),
    ("water_willow", "spike", "#6aa860"),
    ("peat_clod", "mound", "#5a4030"),
    ("snow_salt", "cup", "#c8dce8"),
    ("magnet_weed", "tuft", "#586070"),
    ("oil_spike", "spike", "#b8a040"),
    ("nectar_cup", "cup", "#e08848"),
    ("tannin_bark", "mound", "#8a3828"),
    ("latex_gourd", "bulb", "#88b840"),
    ("wax_berry", "bulb", "#d8d0a0"),
    ("birch_curl", "mound", "#d8c8b0"),
    ("gilt_fungus", "cup", "#d8a020"),
]


def shades(base):
    r, g, b = (int(base[i:i + 2], 16) for i in (1, 3, 5))
    steps = (0.45, 0.7, 1.0, 1.18, 1.38)
    return ramp(*("#%02x%02x%02x" % tuple(min(255, int(v * s)) for v in (r, g, b)) for s in steps))


def tuft(c, r):
    for x, top, lean in ((4, 7, -2), (7, 4, -0.5), (9, 6, 0.8), (12, 8, 2)):
        c.poly([(x - 1, 16), (x + lean, top), (x + 1, 16)], r[1])
        ellipse(c, x + lean, top, 1.5, 1.3, r[3])
        ellipse(c, x + lean - 0.3, top - 0.3, 0.7, 0.6, r[4])


def spike(c, r):
    for x, top in ((5, 5), (8, 2), (11, 4)):
        c.rect(x - 0.4, top + 3, x + 0.4, 16, r[0])
        for k in range(5):
            ellipse(c, x + (0.8 if k % 2 else -0.8), top + k * 1.4, 1.1, 0.9, r[2 + k % 3])


def mound(c, r):
    for cx, cy, rx, ry in ((5, 13.5, 3.6, 2.4), (11, 13.8, 3.4, 2.2), (8, 11.6, 3.8, 2.8)):
        ellipse(c, cx, cy, rx, ry, r[1])
        ellipse(c, cx - 0.4, cy - 0.5, rx * 0.75, ry * 0.65, r[2])
        ellipse(c, cx - 1.1, cy - 1.1, rx * 0.3, ry * 0.28, r[4])
    c.rect(2, 15.2, 14, 16, r[0])


def cup(c, r):
    for x, top in ((5, 9), (11, 7)):
        c.rect(x - 0.5, top, x + 0.5, 16, r[0])
        c.poly([(x - 3, top - 2), (x + 3, top - 2), (x + 1, top + 2), (x - 1, top + 2)], r[2])
        ellipse(c, x, top - 2, 3, 1.1, r[4])
        ellipse(c, x, top - 2, 1.4, 0.5, r[1])


def bulb(c, r):
    c.rect(7.5, 6, 8.5, 16, r[0])
    for cx, cy, size in ((5, 10, 2.6), (10.8, 8.4, 2.4), (8, 4.6, 2.8)):
        ellipse(c, cx, cy, size, size, r[2])
        ellipse(c, cx - size * 0.3, cy - size * 0.3, size * 0.45, size * 0.45, r[4])


SHAPES = {"tuft": tuft, "spike": spike, "mound": mound, "cup": cup, "bulb": bulb}


def flora_specialty_tiles(size):
    tiles = {}
    for name, shape, color in PLANTS:
        c = Cutout(size)
        SHAPES[shape](c, shades(color))
        tiles["specialty_" + name] = c.image()
    return tiles
