"""Plate tiles of the ironclad look samples, 16 px, all drawn here.

A plate is one box a block or so square, so one tile is one plate. `h` tiles run the strake level, `v` tiles
stand it on end. Riveted plates lap: a lit lip, a shadow line and a row of rivets along each long edge.
Welded plates meet flush and carry a bead of overlapping dabs. These are samples: the default pack does not
load them until the look is approved."""
import random

from PIL import Image

from pack_palette import mixed, ramp

PAINT = {
    "hull": ramp("#1b232c", "#2a353f", "#3a4753", "#4c5b68", "#667784"),
    "upper": ramp("#6d7474", "#8e9591", "#aeb3aa", "#c5c8bc", "#dee0d4"),
    "bottom": ramp("#3b1614", "#57211c", "#742d24", "#8d3b2d", "#a9513c"),
    "turret": ramp("#2e3840", "#455158", "#5c6a70", "#748287", "#96a3a4"),
    "buff": ramp("#5c4526", "#7f6136", "#a07d47", "#b8955b", "#d2b47e"),
}
RUST = ramp("#3a1c10", "#5c2d17", "#86431f")
BARE = ramp("#3c3d40", "#6b6c6e", "#a4a5a2")
HOLE, SOOT = (7, 8, 10, 255), (20, 18, 18, 255)


def _plate(r, seed):
    """Flat paint with a few soft patches, so a long side is not one even colour."""
    rnd = random.Random(seed)
    im = Image.new("RGBA", (16, 16), r[2])
    for _ in range(7):
        x, y = rnd.randrange(1, 13), rnd.randrange(3, 12)
        tone = mixed(r[2], r[rnd.choice((1, 3))], .35)
        for dx in range(rnd.randrange(2, 5)):
            im.putpixel((min(15, x + dx), y), tone)
    return im


def _rivet(im, r, x, y):
    im.putpixel((x, y), r[4])
    im.putpixel((x + 1, y), r[3])
    im.putpixel((x, y + 1), r[1])
    im.putpixel((x + 1, y + 1), r[0])


def riveted(r, butt, seed=1):
    """A lapped plate with its rivets; `butt` adds the joint to the next plate on the left edge."""
    im = _plate(r, seed)
    for x in range(16):
        for y, c in ((0, r[4]), (1, r[3]), (14, r[1]), (15, r[0])):
            im.putpixel((x, y), c)
    for x in (2, 7, 12):
        _rivet(im, r, x, 2)
        _rivet(im, r, x, 11)
    if butt:
        for y in range(16):
            im.putpixel((0, y), r[0])
            im.putpixel((1, y), r[3])
        for y in (5, 8):
            _rivet(im, r, 3, y)
    return im


def welded(r, butt, seed=2):
    """A flush plate: the only mark is the bead, a chain of small lit dabs."""
    im = _plate(r, seed)
    shine = mixed(r[4], (255, 255, 255, 255), .25)
    for x in range(16):
        lit = x % 4
        for y, c in ((12, r[1]), (13, shine if lit == 1 else r[4]), (14, r[4] if lit in (0, 1) else r[3]), (15, r[1])):
            im.putpixel((x, y), c)
    if butt:
        for y in range(12):
            lit = y % 4
            for x, c in ((0, shine if lit == 1 else r[4]), (1, r[4] if lit in (0, 1) else r[3]), (2, r[1])):
                im.putpixel((x, y), c)
    return im


def dented(im, r, seed):
    """A shell that did not get through: a bowl, shaded on its upper left and lit on its lower right."""
    im = im.copy()
    rnd = random.Random(seed)
    cx, cy = 7.5 + rnd.uniform(-2, 2), 7.5 + rnd.uniform(-1.5, 1.5)
    for y in range(16):
        for x in range(16):
            dx, dy = x - cx, y - cy
            d = (dx * dx + dy * dy) ** .5
            if d < 6:
                lean = (dx + dy) / (d * 1.42 + 1e-6)
                tone = r[0] if lean < -.45 else r[1] if lean < .1 else r[3] if lean < .65 else r[4]
                im.putpixel((x, y), mixed(im.getpixel((x, y)), tone, .85 if d > 2.2 else .45))
    for dx, dy, c in ((0, 0, BARE[2]), (1, 0, BARE[1]), (0, 1, BARE[0]), (-1, -1, SOOT)):
        im.putpixel((int(cx) + dx, int(cy) + dy), c)
    return im


def cracked(im, r, seed, across):
    """A split with bright torn edges. `across` runs it level, else upright: a plate tears along its grain."""
    im = im.copy()
    rnd = random.Random(seed)
    at = rnd.randrange(6, 10)
    for k in range(16):
        at = max(2, min(13, at + rnd.choice((-1, 0, 0, 1))))
        wide = 2 if 4 <= k <= 11 else 1
        for d, c in [(-1, BARE[2])] + [(w, HOLE) for w in range(wide)] + [(wide, r[0])]:
            im.putpixel((k, at + d) if across else (at + d, k), c)
    return im


def popped(im, seed, vertical):
    """Rivets sheared off: black holes with rust weeping under them."""
    im = im.copy()
    rnd = random.Random(seed)
    for x, y in rnd.sample([(2, 2), (7, 2), (12, 2), (2, 11), (7, 11), (12, 11)], 4):
        # 竖铺先顺时针旋转 2×2 铆钉的左上角，锈水仍向下流。
        if vertical:
            x, y = 14 - y, x
        for dx in range(2):
            for dy in range(2):
                im.putpixel((x + dx, y + dy), HOLE)
        im.putpixel((x + 2, y), BARE[2])
        # 竖铺两颗铆钉相距 5 像素，锈迹止于下一颗之前。
        for dy in range(2, min(5 if vertical else 16, 2 + rnd.randrange(2, 5))):
            im.putpixel((x, min(15, y + dy)), mixed(im.getpixel((x, min(15, y + dy))), RUST[2 - dy % 2], .75))
    return im


def scorched(im, seed):
    """Burnt paint: soot thickest in the middle, bare iron and rust showing through."""
    im = im.copy()
    rnd = random.Random(seed)
    for y in range(16):
        for x in range(16):
            d = ((x - 8) ** 2 + (y - 8) ** 2) ** .5 / 10
            roll = rnd.random()
            if roll > d:
                im.putpixel((x, y), mixed(im.getpixel((x, y)), SOOT, .8 - d * .4))
            elif roll < .07:
                im.putpixel((x, y), RUST[1 + int(roll * 100) % 2])
    return im


def _deck(nails=True):
    r = ramp("#5b432b", "#7d603c", "#9c7b4f", "#b39162", "#c6a777")
    rnd = random.Random(9)
    im = Image.new("RGBA", (16, 16), r[2])
    for row in range(4):
        tone = mixed(r[2], r[rnd.choice((1, 3))], .45)
        for x in range(16):
            for y, c in ((0, mixed(tone, r[4], .35)), (1, tone), (2, tone), (3, r[0])):
                im.putpixel((x, row * 4 + y), c)
        if nails:
            im.putpixel(((row * 7 + 3) % 16, row * 4 + 1), r[0])
    return im


def _inside():
    """The dark behind a torn plate."""
    im = Image.new("RGBA", (16, 16), (16, 17, 20, 255))
    for x in range(16):
        im.putpixel((x, 0), (34, 34, 38, 255))
        im.putpixel((x, 15), HOLE)
    return im


def _bead():
    """A weld seen as a part of its own."""
    r = PAINT["turret"]
    im = Image.new("RGBA", (16, 16), r[3])
    for y in range(16):
        for x in range(16):
            im.putpixel((x, y), (r[4], r[3], r[1])[(x + y // 2) % 3])
    return im


def tiles():
    out = {"rig_nv_deck": _deck(), "rig_nv_deck_long": _deck(nails=False),
           "rig_nv_inside": _inside(), "rig_nv_bead": _bead()}
    for n, (paint, r) in enumerate(PAINT.items()):
        for kind, draw in (("riv", riveted), ("weld", welded)):
            for half, butt in (("a", True), ("b", False)):
                flat = draw(r, butt, seed=n * 7 + (3 if butt else 11))
                for way, turn in (("h", 0), ("v", 90)):
                    name = f"rig_nv_{paint}_{kind}_{way}_{half}"
                    out[name] = flat.rotate(-turn) if turn else flat
                    hurt = {"dent": dented(out[name], r, n + len(half)), "crack": cracked(out[name], r, n * 3 + 1, way == "h"),
                            "scorch": scorched(out[name], n + 5)}
                    if kind == "riv":
                        hurt["pop"] = popped(out[name], n + 2, way == "v")
                    out.update({f"{name}_{k}": v for k, v in hurt.items()})
    return out
