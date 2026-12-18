"""Machine casings, cables and pipes. Machines are pale pearl-metal blocks with a
colored display panel; cables and pipes are glossy colored tubes marked with
chevrons that point along the flow. Color is the code: amber power, green items,
blue fluids, cyan processing, violet storage."""
from pack_palette import RAMPS, TILE, h, new_tile, noise_tile

PEARL, HULL, GLOW, VIOLET = RAMPS["pearl"], RAMPS["hull"], RAMPS["glow"], RAMPS["violet"]
AMBER, TEAL, STEEL = RAMPS["amber"], RAMPS["teal"], RAMPS["steel"]
GREEN, WATER = RAMPS["tubegreen"], RAMPS["water"]


def casing(seed, kind, trim=None):
    """Pale metal with a bright top-left edge, shaded bottom-right and chamfered corners."""
    img = noise_tile(PEARL[2:5], seed, contrast=0.16)
    for i in range(1, TILE - 1):
        img.putpixel((i, 1), PEARL[4])
        img.putpixel((1, i), PEARL[4])
        img.putpixel((i, TILE - 2), PEARL[1])
        img.putpixel((TILE - 2, i), PEARL[1])
    for i in range(TILE):
        for p in ((i, 0), (i, TILE - 1), (0, i), (TILE - 1, i)):
            img.putpixel(p, PEARL[0])
    for p in ((1, 1), (TILE - 2, 1), (1, TILE - 2), (TILE - 2, TILE - 2), (2, 2), (TILE - 3, 2)):
        img.putpixel(p, PEARL[1] if p[1] > 2 else PEARL[3])
    if kind == "side":
        for x in range(3, TILE - 3):
            img.putpixel((x, 7), PEARL[1])
            img.putpixel((x, 8), PEARL[4])
    if kind == "top":
        for k in range(3, TILE - 3):
            img.putpixel((k, 3), PEARL[1])
            img.putpixel((3, k), PEARL[1])
            img.putpixel((k, TILE - 4), PEARL[4])
            img.putpixel((TILE - 4, k), PEARL[4])
    if trim:
        for x in range(3, TILE - 3):
            img.putpixel((x, TILE - 4), trim[3])
            img.putpixel((x, TILE - 3), trim[1])
    return img


def panel(img, colors, x0=3, y0=3, x1=13, y1=11):
    """Colored display window with a dark bezel."""
    for y in range(y0, y1):
        for x in range(x0, x1):
            edge = x in (x0, x1 - 1) or y in (y0, y1 - 1)
            img.putpixel((x, y), HULL[1] if edge else colors[0] if y < y0 + 2 else colors[1])


def leds(img, y, colors):
    for k, x in enumerate((4, 6, 8)):
        img.putpixel((x, y), colors[4 - k % 2])
    img.putpixel((11, y), colors[2])


def plot(img, pts, color):
    for p in pts:
        img.putpixel(p, color)


def front_generator():
    img = casing(201, "front", AMBER)
    panel(img, AMBER)
    plot(img, [(9, 4), (8, 5), (7, 6), (6, 7), (7, 7), (8, 7), (7, 8), (6, 9), (8, 6), (9, 5)], AMBER[4])
    plot(img, [(8, 4), (7, 5), (6, 6), (7, 9)], AMBER[3])
    leds(img, 12, AMBER)
    return img


def front_press():
    img = casing(211, "front", GLOW)
    panel(img, GLOW)
    for x in range(5, 11):
        img.putpixel((x, 4), GLOW[3])
        img.putpixel((x, 9), GLOW[3])
    for x in range(6, 10):
        img.putpixel((x, 6), GLOW[4])
        img.putpixel((x, 7), GLOW[3])
    plot(img, [(7, 5), (8, 5), (7, 8), (8, 8)], GLOW[4])
    leds(img, 12, GLOW)
    return img


def front_assembler():
    img = casing(221, "front", GLOW)
    panel(img, GLOW)
    for x in range(5, 12):
        img.putpixel((x, 5), GLOW[2])
        img.putpixel((x, 8), GLOW[2])
    for y in (6, 7):
        img.putpixel((8, y), GLOW[3])
    plot(img, [(5, 5), (8, 5), (11, 5), (5, 8), (8, 8), (11, 8)], GLOW[4])
    leds(img, 12, GLOW)
    return img


def front_warehouse():
    """A drive bay: dark slots set into pale metal, each with a violet status light."""
    img = casing(231, "front", VIOLET)
    for row, y in enumerate((3, 6, 9)):
        for col, x in enumerate((3, 7)):
            for dy in range(2):
                for dx in range(5):
                    img.putpixel((x + dx, y + dy), HULL[0] if dy else HULL[2])
            img.putpixel((x + 4, y), VIOLET[4] if h(col, row, 233) > 0.35 else HULL[3])
    return img


def tube_core(ramp):
    """A glossy bead with a dark diamond in the middle."""
    img = new_tile()
    for y in range(4, 12):
        for x in range(4, 12):
            edge = x in (4, 11) or y in (4, 11)
            img.putpixel((x, y), ramp[0] if edge else ramp[4] if (x, y) in ((5, 5), (6, 5), (5, 6)) else ramp[3] if y < 8 else ramp[2])
    plot(img, [(7, 6), (6, 7), (8, 7), (7, 8)], ramp[0])
    img.putpixel((7, 7), ramp[4])
    return img


def tube_arm(ramp):
    """A glossy tube with chevrons that point along the flow."""
    img = new_tile()
    for y in range(4, 12):
        for x in range(TILE):
            edge = y in (4, 11)
            img.putpixel((x, y), ramp[0] if edge else ramp[4] if y == 5 else ramp[3] if y < 8 else ramp[2])
    for x in range(1, TILE - 1, 5):
        plot(img, [(x, 6), (x + 1, 7), (x, 8)], ramp[0])
        plot(img, [(x + 1, 6), (x + 2, 7), (x + 1, 8)], ramp[1])
    return img


def cable_core():
    return tube_core(AMBER)


def cable_arm():
    return tube_arm(AMBER)


def pipe_core():
    return tube_core(GREEN)


def pipe_arm():
    return tube_arm(GREEN)


def plate():
    img = casing(241, "top")
    for i in range(3, TILE - 3):
        img.putpixel((i, i), PEARL[1])
        img.putpixel((i + 1, i), PEARL[4])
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
