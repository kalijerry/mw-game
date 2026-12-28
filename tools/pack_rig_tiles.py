"""Shared material tiles of the machine rigs.

Every tile has a one-pixel lit edge at the top and left and a dark one at the bottom
and right. The mesher samples a face from both ends inward, so a face of any size
keeps its own bevel and all machines can share this one small set."""
import random
from functools import partial

from PIL import Image

import pack_fine_plates as fine
from pack_palette import RAMPS, mixed as _mix, ramp, upscale

R = RAMPS
# Few colors, shared with the hand-drawn blocks (docs/guides/art-style.md): cool steel, dark iron,
# brass, warm wood, brick and one muted accent red. Each ramp runs dark to light.
STEEL = ramp("#444b54", "#5f6871", "#858e94", "#a3aaad", "#c6cbca")
CAST = ramp("#27282c", "#35373c", "#474a50", "#5c6066", "#74797d")
BRASS = ramp("#664323", "#8f6531", "#b98b45", "#d6ae62", "#edd391")
WOOD = ramp("#49311f", "#62442b", "#805b39", "#9b744a", "#b58e5f")
BRICK = ramp("#5f3226", "#86422f", "#a35339", "#b96a47", "#cd8a62")
REDPAINT = ramp("#4f201d", "#6e2b25", "#93392e", "#b14936", "#c96245")
MACHINE = ramp("#2f3f3a", "#3f554d", "#536c60", "#687f70", "#859887")
BRONZE = ramp("#4a3324", "#6d4b30", "#8f6840", "#ab8555", "#cfab78")
WHITE = ramp("#7d8794", "#a5aeba", "#c4cbd4", "#dbe0e6", "#f6f8fa")
GRAY = ramp("#53575d", "#6f747a", "#8a8f93", "#a5a9aa", "#c8cacb")
BLACK = ramp("#14161b", "#1d2027", "#282c35", "#373c47", "#535a68")
CANVAS = ramp("#96794a", "#bf9f68", "#dcc08a", "#ecd7a8", "#f8ebca")
LEATHER = ramp("#3a2219", "#573426", "#744a34", "#906246", "#b3855f")


def _base(r, mid=2):
    """A clean plate: one flat color, a lit top and left edge, a dark bottom and right edge."""
    im = Image.new("RGBA", (16, 16), r[mid])
    for k in range(16):
        im.putpixel((k, 15), r[mid - 1])
        im.putpixel((15, k), r[mid - 1])
    for k in range(16):
        im.putpixel((k, 0), r[mid + 1])
        im.putpixel((0, k), r[mid + 1])
    im.putpixel((0, 0), r[min(4, mid + 2)])
    im.putpixel((15, 15), r[max(0, mid - 2)])
    return im


def _rect(im, x0, y0, x1, y1, c):
    for y in range(y0, y1):
        for x in range(x0, x1):
            im.putpixel((x, y), c)


def _rivets(im, r):
    for x, y in ((2, 2), (13, 2), (2, 13), (13, 13)):
        im.putpixel((x, y), r[4])
        im.putpixel((min(15, x + 1), min(15, y + 1)), r[0])
    return im


def _brick(r):
    """Four courses of running-bond brick: two tones, a lit top row, mortar between."""
    im = Image.new("RGBA", (16, 16), r[0])
    for row in range(4):
        shift = 0 if row % 2 else 4
        for x in range(16):
            for y in range(3):
                if (x + shift) % 8 == 7:
                    continue
                tone = 2 if ((x + shift) // 8 % 2 + row) % 3 else 3
                im.putpixel((x, row * 4 + y), _mix(r[tone], r[4], .4) if y == 0 else r[tone])
    return im


def _timber(r):
    """Upright boards: a shaded seam with a lit edge beside it."""
    im = _base(r)
    for x in (5, 10):
        _rect(im, x, 1, x + 1, 15, r[0])
        _rect(im, x + 1, 1, x + 2, 15, r[3])
    return im


def _slats(r):
    """Cross slats of a rubber belt, one every four rows."""
    im = Image.new("RGBA", (16, 16), r[1])
    for y in range(0, 16, 4):
        for k, c in ((0, r[3]), (1, r[2]), (3, r[0])):
            _rect(im, 0, y + k, 16, y + k + 1, c)
    return im


def _ripples(r, mid):
    """Liquid surface: two short bright lines and their shadows."""
    im = Image.new("RGBA", (16, 16), r[mid])
    for x, y in ((3, 4), (8, 11)):
        _rect(im, x, y, x + 5, y + 1, r[mid + 1])
        _rect(im, x + 1, y + 1, x + 6, y + 2, r[mid - 1])
    return im


def _stripes(a, b, step=2, across=False):
    im = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            k = (y if across else x) % (step * 2)
            im.putpixel((x, y), (a[3] if k == 0 else a[2]) if k < step else b[1])
    return im


def _hazard():
    im = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            im.putpixel((x, y), HAZARD[3] if (x + y) % 8 < 4 else CAST[1])
    return im


def _glow(colors):
    """Hot surface: rings from a dark rim to the brightest middle."""
    im = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            ring = min(x, y, 15 - x, 15 - y)
            im.putpixel((x, y), colors[min(len(colors) - 1, ring // 2)])
    return im


def _flat(c, edge=None):
    im = Image.new("RGBA", (16, 16), c)
    if edge:
        for k in range(16):
            for p in ((k, 0), (0, k)):
                im.putpixel(p, edge)
    return im


def _gauge():
    im = Image.new("RGBA", (16, 16), WHITE[3])
    for k, c in ((3, BLACK[1]), (12, R["crystal"][3])):
        _rect(im, k, 7, k + 1, 9, c)
    for p in ((8, 3), (5, 4), (11, 4), (4, 6), (11, 6)):
        im.putpixel(p, BLACK[1])
    for k in range(16):
        for p in ((k, 0), (k, 1), (0, k)):
            im.putpixel(p, BRASS[3])
    return im


def _vent(r):
    im = _base(r)
    for y in range(3, 14, 3):
        _rect(im, 2, y, 14, y + 1, r[0])
        _rect(im, 2, y + 1, 14, y + 2, r[3])
    return im


def _screen():
    g = R["glow"]
    im = Image.new("RGBA", (16, 16), R["hull"][0])
    for x, top in ((2, 9), (4, 6), (6, 8), (8, 4), (10, 5), (12, 3)):
        _rect(im, x, top, x + 1, 13, g[3])
    _rect(im, 2, 13, 14, 14, g[2])
    return im


def _board():
    im = _base(ramp("#0f3a2a", "#17533a", "#1f7050", "#2f9068", "#58b98c"))
    rnd = random.Random(5)
    for _ in range(9):
        x, y = rnd.randrange(1, 14), rnd.randrange(1, 14)
        im.putpixel((x, y), R["gold"][3])
        im.putpixel((x + 1, y), R["gold"][2])
    return im


# glowing tiles are drawn brighter than white by the renderer, so they start from the dark end
FIRE = [R["amber"][k] for k in (0, 1, 1, 2, 3)]
HOT = [R["amber"][k] for k in (1, 1, 2)]
HAZARD = [BRASS[2]] * 5


def tiles(size=16):
    """Every rig tile by name. Above 16 px the plates are drawn finer; small signs and glows are enlarged."""
    drawn = [_base, _rivets, _brick, _timber, _vent]
    if size > 16:
        drawn = [partial(fine.base, size), fine.rivets, partial(fine.brick, size), partial(fine.timber, size), partial(fine.vent, size)]
    base, rivets, brick, timber, vent = drawn
    hazard = fine.hazard(size, HAZARD, CAST) if size > 16 else _hazard()
    out = {
        "brick": brick(BRICK), "stone": brick(R["slate"]), "timber": timber(WOOD),
        "darkwood": timber(R["bark"]), "leather": _stripes(LEATHER, LEATHER, 2, True),
        "bronze": base(BRONZE), "copper": base(R["copper"]), "brass": base(BRASS),
        "cast": base(CAST), "cast_rivet": rivets(base(CAST), CAST),
        "steel": base(STEEL), "steel_rivet": rivets(base(STEEL), STEEL),
        "bright": base(STEEL, 3), "green": base(MACHINE),
        "green_rivet": rivets(base(MACHINE), MACHINE), "red": base(REDPAINT),
        "white": base(WHITE), "gray": base(GRAY), "graphite": base(BLACK),
        "vent": vent(CAST), "vent_white": vent(WHITE), "coil": _stripes(R["copper"], BRONZE, 1),
        "coil_across": _stripes(R["copper"], BRONZE, 1, True), "thread": _stripes(STEEL, CAST, 1),
        "chute": _stripes(CAST, CAST, 2, True), "canvas": base(CANVAS),
        "belt": _slats(CAST), "hazard": hazard, "soot": base(R["coal"], 1),
        "gauge": _gauge(), "screen": _screen(), "board": _board(),
        "fire": _glow(FIRE), "hot": _glow(HOT), "ember": _glow([R["coal"][1], R["amber"][0], R["amber"][1]]),
        "dull": _glow([R["amber"][0], R["amber"][1], R["amber"][1]]),
        "spark": _flat(R["amber"][2]), "cyan": _flat(R["glow"][1], R["glow"][2]),
        "violet": _flat(R["violet"][1], R["violet"][2]), "light": _flat(WHITE[4]),
        "lamp_green": _flat(R["tubegreen"][1], R["tubegreen"][2]),
        "lamp_amber": _flat(R["amber"][1], R["amber"][2]), "lamp_red": _flat(R["crystal"][1], R["crystal"][2]),
        "ore": base(R["iron"]), "ingot": base(R["tin"], 3), "puff": _flat((238, 240, 244, 255)),
        "smoke": base(R["coal"], 3), "ceramic": base(R["quartz"], 3),
        "water": _ripples(ramp("#1d4a63", "#2a6580", "#3a809a", "#55a0b5", "#8cc8d4"), 2),
        "slurry": _ripples(ramp("#3a2b20", "#523d2c", "#6b513a", "#836648", "#a08260"), 2),
        "froth": _ripples(ramp("#8d9088", "#a9ada2", "#c2c6ba", "#d8dbd0", "#eef0e8"), 2),
        "void": base(R["violet"], 1),
    }
    return {"rig_" + k: upscale(v, size // v.width) for k, v in out.items()}
