"""Machine casings, cables, pipes and plates: smooth dark hulls with thin seams
and glowing screens. The glow color tells the role: amber for power, cyan for
processing and fluids, violet for storage."""
from pack_palette import RAMPS, TILE, h, new_tile, noise_tile

HULL, GLOW, VIOLET = RAMPS["hull"], RAMPS["glow"], RAMPS["violet"]
AMBER, TEAL, STEEL = RAMPS["amber"], RAMPS["teal"], RAMPS["steel"]


def casing(seed, kind, trim=None):
    """Dark hull with a lit top-left edge, a recessed seam and a thin color trim."""
    img = noise_tile(HULL[1:4], seed, bias=0.0, contrast=0.18)
    for i in range(1, TILE - 1):
        img.putpixel((i, 1), HULL[4])
        img.putpixel((1, i), HULL[3])
        img.putpixel((i, TILE - 2), HULL[0])
        img.putpixel((TILE - 2, i), HULL[0])
    for i in range(TILE):
        for p in ((i, 0), (i, TILE - 1), (0, i), (TILE - 1, i)):
            img.putpixel(p, HULL[0])
    for p in ((1, 1), (TILE - 2, 1), (1, TILE - 2), (TILE - 2, TILE - 2)):
        img.putpixel(p, HULL[0])
    if kind == "side":
        for x in range(3, TILE - 3):
            img.putpixel((x, 7), HULL[0])
            img.putpixel((x, 8), HULL[3])
    if kind == "top":
        for k in range(3, TILE - 3):
            img.putpixel((k, 3), HULL[0])
            img.putpixel((3, k), HULL[0])
            img.putpixel((k, TILE - 4), HULL[3])
            img.putpixel((TILE - 4, k), HULL[3])
    if trim:
        for x in range(3, TILE - 3):
            img.putpixel((x, TILE - 4), trim[3])
            img.putpixel((x, TILE - 3), trim[1])
    return img


def screen(img, colors):
    """Recessed dark display window with a bezel."""
    for y in range(3, 11):
        for x in range(3, 13):
            edge = x in (3, 12) or y in (3, 10)
            img.putpixel((x, y), HULL[4] if edge and (x == 3 or y == 3) else HULL[1] if edge else HULL[0])
    return colors


def leds(img, y, colors):
    for k, x in enumerate((4, 6, 8)):
        img.putpixel((x, y), colors[4 - k % 2])
    img.putpixel((11, y), colors[2])


def plot(img, pts, color, shadow=None):
    for x, y in pts:
        img.putpixel((x, y), color)
        if shadow:
            img.putpixel((x + 1, y + 1), shadow) if img.getpixel((x + 1, y + 1)) == HULL[0] else None


def front_generator():
    img = casing(201, "front", AMBER)
    screen(img, AMBER)
    bolt = [(9, 4), (8, 5), (7, 6), (6, 7), (7, 7), (8, 7), (7, 8), (6, 9), (8, 6), (9, 5)]
    plot(img, bolt, AMBER[4])
    for p in ((8, 4), (7, 5), (6, 6), (7, 9)):
        img.putpixel(p, AMBER[2])
    leds(img, 12, AMBER)
    return img


def front_press():
    img = casing(211, "front", GLOW)
    screen(img, GLOW)
    for x in range(5, 11):
        img.putpixel((x, 4), GLOW[3])
        img.putpixel((x, 9), GLOW[3])
    for x in range(6, 10):
        img.putpixel((x, 6), GLOW[4])
        img.putpixel((x, 7), GLOW[2])
    for p in ((7, 5), (8, 5), (7, 8), (8, 8)):
        img.putpixel(p, GLOW[1])
    leds(img, 12, GLOW)
    return img


def front_assembler():
    img = casing(221, "front", GLOW)
    screen(img, GLOW)
    nodes = [(5, 5), (8, 5), (11, 5), (5, 8), (8, 8), (11, 8)]
    for a, b in zip(nodes, nodes[1:]):
        if a[1] == b[1]:
            for x in range(a[0], b[0] + 1):
                img.putpixel((x, a[1]), GLOW[1])
    for x, y in nodes:
        img.putpixel((x, y), GLOW[4])
    for y in (6, 7):
        img.putpixel((8, y), GLOW[2])
    leds(img, 12, GLOW)
    return img


def front_warehouse():
    """A drive bay: rows of small slots with violet status lights."""
    img = casing(231, "front", VIOLET)
    for row, y in enumerate((3, 6, 9)):
        for col, x in enumerate((3, 6, 9)):
            for dy in range(2):
                for dx in range(3):
                    img.putpixel((x + dx, y + dy), HULL[0] if dy else HULL[1])
            lit = h(col, row, 233) > 0.35
            img.putpixel((x + 2, y), VIOLET[4] if lit else HULL[4])
    return img


def cable_core():
    img = new_tile()
    for y in range(5, 11):
        for x in range(5, 11):
            edge = x in (5, 10) or y in (5, 10)
            img.putpixel((x, y), HULL[0] if edge else AMBER[3] if 7 <= x <= 8 and 7 <= y <= 8 else HULL[2])
    return img


def cable_arm():
    img = new_tile()
    for y in range(5, 11):
        for x in range(TILE):
            edge = y in (5, 10)
            img.putpixel((x, y), HULL[0] if edge else HULL[3] if y == 6 else HULL[2])
    for x in range(TILE):
        img.putpixel((x, 7), AMBER[3])
        img.putpixel((x, 8), AMBER[1] if x % 4 else AMBER[4])
    return img


def pipe_core():
    img = new_tile()
    for y in range(4, 12):
        for x in range(4, 12):
            edge = x in (4, 11) or y in (4, 11)
            img.putpixel((x, y), HULL[0] if edge else GLOW[4] if (x, y) == (6, 6) else GLOW[2] if y < 8 else GLOW[1])
    return img


def pipe_arm():
    img = new_tile()
    for y in range(4, 12):
        for x in range(TILE):
            edge = y in (4, 11)
            img.putpixel((x, y), HULL[0] if edge else GLOW[3] if y == 5 else GLOW[2] if y < 8 else GLOW[1])
    for x in (2, 13):
        for y in range(4, 12):
            img.putpixel((x, y), HULL[3] if y not in (4, 11) else HULL[0])
    return img


def plate():
    img = casing(241, "top")
    for i in range(3, TILE - 3):
        img.putpixel((i, i), HULL[0])
        img.putpixel((i, i + 1) if i + 1 < TILE - 2 else (i, i), HULL[4])
    return img


def machine_tiles():
    fronts = {
        "generator": (front_generator(), AMBER), "press": (front_press(), GLOW),
        "assembler": (front_assembler(), GLOW), "warehouse": (front_warehouse(), VIOLET),
    }
    tiles = {}
    for i, (name, (front, trim)) in enumerate(fronts.items()):
        tiles[name + "_front"] = front
        tiles[name + "_side"] = casing(300 + i, "side", trim)
        tiles[name + "_top"] = casing(310 + i, "top")
    tiles.update({
        "cable_core": cable_core(), "cable_arm": cable_arm(),
        "pipe_core": pipe_core(), "pipe_arm": pipe_arm(), "plate": plate(),
    })
    return tiles
