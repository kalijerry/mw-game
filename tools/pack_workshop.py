"""Tiles and shapes of the workshop blocks players see all day: the furnace, the conveyor, the drive
shaft, and the pale floor and wall. Every pixel belongs to a frame, a panel, a seam or a rivet; no
grain is scattered over them (docs/guides/art-style.md). Plain iron and brass parts reuse the rig plates.
"""
from pack_canvas import Canvas
from pack_palette import mixed, ramp

STEEL = ramp("#444b54", "#5f6871", "#858e94", "#a3aaad", "#c6cbca")
IRON = ramp("#27282c", "#35373c", "#474a50", "#5c6066", "#74797d")
BRASS = ramp("#664323", "#8f6531", "#b98b45", "#d6ae62", "#edd391")
BRICK = ramp("#5f3226", "#86422f", "#a35339", "#b96a47", "#cd8a62")
MORTAR = ramp("#8d8175", "#aea292")
# the fire is drawn brighter than white by the renderer, so it starts from the dark end
FIRE = ramp("#190c0a", "#4a170d", "#7c2c10", "#a84a14", "#c96d1d", "#dd9230")
TURNS = (("", None), ("_east", 270), ("_south", 180), ("_west", 90))  # counter-clockwise degrees for PIL


def _hearth_brick(c):
    c.rect(0, 0, 16, 16, MORTAR[0])
    for row in range(4):
        y = row * 4
        cuts = (0, 8, 16) if row % 2 == 0 else (-4, 4, 12, 20)
        for k, (a, b) in enumerate(zip(cuts, cuts[1:])):
            tone = 3 if (row + k) % 3 == 0 else 2
            c.rect(a, y, b - 1, y + 3, BRICK[tone])
            c.rect(a, y, b - 1, y + 1, BRICK[tone + 1])


def _hearth_fire(c):
    c.rect(0, 0, 16, 16, FIRE[0])
    for x, reach in enumerate((2, 3, 4, 3, 5, 7, 5, 4, 6, 8, 6, 4, 5, 3, 3, 2)):
        top = max(0, 13 - reach - 3)
        for y in range(top, 14):
            depth = (y - top + 1) / (reach + 4)
            c.pixel(x, y, FIRE[1 + min(4, int(depth * 4.5))])
    for x in (2, 6, 11):
        c.rect(x, 13, x + 3, 14, FIRE[1])


def _hearth_band(c):
    c.rect(0, 0, 16, 16, IRON[2])
    c.rect(0, 0, 16, 1, IRON[3])
    c.rect(0, 15, 16, 16, IRON[1])
    for x, y in ((1, 1), (13, 1), (1, 13), (13, 13)):
        c.rect(x, y, x + 2, y + 1, BRASS[3])
        c.rect(x, y + 1, x + 2, y + 2, BRASS[1])


def _belt_slats(c):
    """Seen from above with the cargo going down the tile (+z)."""
    for y in range(0, 16, 4):
        for k, tone in enumerate((3, 2, 1, 0)):
            c.rect(0, y + k, 16, y + k + 1, IRON[tone])
    for x, y in ((7, 9), (8, 9), (6, 8), (7, 8), (8, 8), (9, 8), (5, 7), (6, 7), (9, 7), (10, 7), (5, 6), (10, 6)):
        c.pixel(x, y, BRASS[2])


def _rail_side(c):
    c.rect(0, 0, 16, 16, STEEL[2])
    c.rect(0, 9, 16, 10, STEEL[4])  # rows 9..12 are what a rail shows from the side
    c.rect(0, 12, 16, 13, STEEL[0])
    for x, y, tone in ((7, 10, 4), (8, 10, 2), (7, 11, 2), (8, 11, 0)):
        c.pixel(x, y, BRASS[tone])


def _rail_top(c):
    c.rect(0, 0, 16, 16, STEEL[3])
    for x in (0, 14):
        c.rect(x, 0, x + 1, 16, STEEL[4])
        c.rect(x + 1, 0, x + 2, 16, STEEL[2])
        for y in (3, 11):
            c.pixel(x, y, BRASS[3])
            c.pixel(x + 1, y, BRASS[1])


def _shaft_rod(c):
    """A round steel bar: the four wide rods sample pixels 6..9 across, whichever way they run."""
    c.rect(0, 0, 16, 16, STEEL[2])
    for k, tone in ((6, 4), (7, 3), (9, 1)):
        c.rect(k, 0, k + 1, 16, STEEL[tone])
        c.rect(0, k, 16, k + 1, STEEL[tone])
    c.rect(6, 6, 10, 10, STEEL[2])


def _plain_floor(c):
    edge = 1 if c.size == 16 else 0.5  # finer sizes get a finer seam, not an enlarged one
    lit, seam = (177, 174, 166, 255), (158, 155, 147, 255)
    c.rect(0, 0, 16, 16, (170, 167, 159, 255))
    c.rect(0, 0, 16 - edge, edge, lit)
    c.rect(0, 0, edge, 16 - edge, lit)
    c.rect(0, 16 - edge, 16, 16, seam)
    c.rect(16 - edge, 0, 16, 16, seam)


def _plain_wall(c):
    edge = 1 if c.size == 16 else 0.5
    wall = (195, 188, 174, 255)
    c.rect(0, 0, 16, 16, wall)
    c.rect(0, 16 - edge, 16, 16, mixed(wall, (150, 142, 128, 255), 0.35))


def _draw(painter, size):
    c = Canvas(size)
    painter(c)
    return c.image()


def surfaces(size=16):
    """The pale floor and wall; they replace the noisy stone patterns of the same names."""
    return {"polished_stone": _draw(_plain_floor, size), "concrete": _draw(_plain_wall, size)}


def workshop_tiles():
    """Furnace, conveyor and shaft tiles, drawn at 16 px; larger sizes are refined from these."""
    out = {name: _draw(painter, 16) for name, painter in (
        ("hearth_brick", _hearth_brick), ("hearth_fire", _hearth_fire), ("hearth_band", _hearth_band),
        ("belt_rail_side", _rail_side), ("shaft_rod", _shaft_rod))}
    for name, painter in (("belt_slats", _belt_slats), ("belt_rail_top", _rail_top)):
        tile = _draw(painter, 16)
        for way, turn in TURNS:
            out[name + way] = tile if turn is None else tile.rotate(turn)
    return out


def furnace_boxes(box, flame):
    """A brick hearth on an iron plinth: a brass door frame, grate bars, a banded lintel and a chimney."""
    iron, brass, brick = "rig_cast", "rig_brass", "hearth_brick"
    lit = {**box([4, 2, 6], [12, 9, 7], "hearth_fire"), "glow": True}
    return [box([0, 0, 0], [16, 2, 16], iron),
            box([1, 2, 1], [4, 11, 15], brick), box([12, 2, 1], [15, 11, 15], brick),
            box([4, 2, 7], [12, 11, 15], brick), box([4, 9, 1], [12, 11, 7], brick), lit,
            box([3, 2, 0], [4, 9, 1], brass), box([12, 2, 0], [13, 9, 1], brass), box([3, 9, 0], [13, 10, 1], brass),
            box([0, 11, 0], [16, 13, 16], "hearth_band"), box([2, 13, 2], [14, 14, 14], brick),
            box([5, 14, 5], [11, 15, 11], iron), box([4, 15, 4], [12, 16, 12], {"all": iron, "up": "soot"}),
            flame([4.5, 2, 3], [7.5, 6, 4]), flame([8.5, 2, 3], [11.5, 5.5, 4]),
            *[box([x, 2, 2], [x + 1, 5, 3], iron) for x in (6, 9)]]
