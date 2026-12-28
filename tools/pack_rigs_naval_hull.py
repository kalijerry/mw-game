"""Look sample of a whole ironclad hull, about 116 blocks long and 17 in the beam, bow to the east.

Every plate is its own box, set along the curve of the side, so a hit can dent, open or tear out single
plates. The waterline lies `WL` units above the rig's floor. Samples only (no `BLOCKS`)."""
import math
import random

from pack_rig_kit import box, drum, group, puffs, rig
from pack_rigs_naval import tile

L, CZ, HALF = 1856, 144, 137
WL, DECK = 48, 128
# (bottom, top, paint, how far the course stands out)
COURSES = ((0, 16, "bottom", -16), (16, 32, "bottom", -6), (32, 48, "bottom", 0), (48, 56, "buff", 1), (56, 72, "hull", 4),
           (72, 88, "hull", 4), (88, 104, "hull", 0), (104, 120, "hull", -1), (120, 128, "upper", -1))
HOLE_X, HOLE_Y = 968, 70


def half(x):
    if x < 260:
        return HALF * math.sqrt(max(0, 1 - ((260 - x) / 300) ** 2))
    if x > 1270:
        return max(3, HALF * (1 - ((x - 1270) / (L - 1270)) ** 1.8))
    return HALF


def stations(out):
    """The side cut into chords about a plate long, `out` units outside the plain line."""
    pts, x = [(0, half(0) + out)], 0
    while x < L:
        nx = min(L, x + 16)
        while nx - x > 2 and math.hypot(nx - x, half(nx) - half(x)) > 16:
            nx -= 1
        x = nx
        pts.append((x, max(2, half(x) + out)))
    return pts


def on_side(side, a, b, y0, y1, tex, deep=4, proud=0, inset=0, swing=0, glow=False):
    """A box lying along the chord from `a` to `b` on one side; `swing` hinges it open about its aft end."""
    (xa, wa), (xb, wb) = a, b
    mx, long = (xa + xb) / 2, math.hypot(xb - xa, wb - wa) + .5
    mz = CZ + side * ((wa + wb) / 2 - inset)
    deg = -math.degrees(math.atan2(side * (wb - wa), xb - xa))
    lo, hi = sorted((mz + side * proud, mz + side * (proud - deep)))
    pivot = (mx, 0, mz)
    if swing:
        deg += -side * swing
    return box(mx - long / 2, y0, lo, mx + long / 2, y1, hi, tex, turn=("y", round(deg, 2), pivot), glow=glow)


def plates(side, hurt):
    rnd = random.Random(11 + side)
    out = []
    for row, (y0, y1, paint, stand) in enumerate(COURSES):
        pts = stations(stand)
        for i, (a, b) in enumerate(zip(pts, pts[1:])):
            mx, my = (a[0] + b[0]) / 2, (y0 + y1) / 2
            damage, inset, swing = None, 0, 0
            if hurt and side > 0:
                near = ((mx - HOLE_X) / 62) ** 2 + ((my - HOLE_Y) / 30) ** 2
                if near < 1:
                    continue
                if near < 2.3:
                    damage = rnd.choice(("crack", "pop", "scorch", "crack"))
                    swing, inset = rnd.choice((-34, -18, 22, 40)), -2
                elif near < 4.5:
                    damage, inset = rnd.choice(("scorch", "dent", "pop")), rnd.uniform(0, 2)
                # a seam split along the armour belt, running aft from the hole
                if row == 5 and 700 < mx < HOLE_X - 90:
                    damage, inset = "crack", 1.5
                # shot marks elsewhere
                for hx, hy in ((380, 96), (540, 64), (1180, 90), (1420, 76)):
                    if abs(mx - hx) < 17 and abs(my - hy) < 17:
                        damage, inset = "dent", 3
                    elif abs(mx - hx) < 34 and abs(my - hy) < 26:
                        damage = "pop"
            kind = "riv"
            tex = tile(paint, kind, "h", "ab"[(i + row) % 2], damage)
            out.append(on_side(side, a, b, y0, y1, tex, inset=inset, swing=swing))
            if stand == 4:  # the armour belt carries its big bolts proud of the plate
                for dx in (.25, .75):
                    at = lambda t: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
                    if damage not in ("crack",) and not swing:
                        out.append(on_side(side, at(dx - .06), at(dx + .06), y1 - 4, y1 - 2, "steel", deep=1, proud=.9, inset=inset))
    # wooden rubbing strake, gunwale and the rail above it
    pts = stations(0)
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        broken = hurt and side > 0 and abs((a[0] + b[0]) / 2 - HOLE_X) < 90
        if not broken:
            out += [on_side(side, a, b, 118, 122, "darkwood", deep=4, proud=3), on_side(side, a, b, 127, 130, "graphite", deep=8, proud=1)]
            out += [on_side(side, a, b, y, y + 1.4, "brass", deep=1.4, inset=2) for y in (138, 143)]
            if i % 2 == 0:
                out.append(on_side(side, a, (a[0] + 1.6, a[1]), 130, 145, "graphite", deep=1.6, inset=2))
        # deck margin, which hides the steps of the planking
        if not broken:
            out.append(on_side(side, a, b, 126.5, 128.4, "cast", deep=18, inset=3))
    return out


def portholes(side, hurt):
    out = []
    pts = stations(0)
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        if i % 4 != 2 or not 120 < a[0] < 1700 or (hurt and side > 0 and abs(a[0] - HOLE_X) < 130):
            continue
        ring = on_side(side, a, b, 0, 1, "brass", proud=1)
        x, z = ring["turn"]["pivot"][0], ring["turn"]["pivot"][2]
        deg = ring["turn"]["deg"]
        for radius, tex, out_by, hollow in ((5, "brass", 1.2, 3), (3, "soot", .4, 0)):
            span = tuple(sorted((z - side * 1, z + side * out_by)))
            d = drum("z", (x, 112, 0), radius, span, tex, hollow=hollow, sides=10, turn=("y", deg, (x, 0, z)))
            out.append(d)
    return out


def deck(hurt):
    out = []
    for x in range(0, L - 16, 16):
        w = min(half(x), half(x + 16)) - 3
        if w < 6:
            continue
        z = CZ - w
        while z < CZ + w - .1:
            nz = min(CZ + w, z + 32)
            torn = hurt and abs(x + 8 - HOLE_X) < 48 and nz > CZ + 80
            if not torn:
                scorch = hurt and abs(x + 8 - HOLE_X) < 80 and nz > CZ + 40
                out.append(box(x, 122, z, x + 16, 128, nz, "soot" if scorch and (x + int(z)) % 3 == 0 else "nv_deck"))
            z = nz
    return out


def ends():
    """Flat stern plates, the stem post and the ram under the waterline."""
    w = half(0)
    out = [box(0, y0, CZ - w - stand, 4, y1, CZ + w + stand, tile(paint, half="a")) for y0, y1, paint, stand in COURSES if stand >= -6]
    out += [box(L - 6, 24, CZ - 4, L + 6, 134, CZ + 4, "cast_rivet"), box(L - 2, 130, CZ - 2.5, L + 10, 140, CZ + 2.5, "brass")]
    out += [box(L - 10 + 9 * k, 16 + 4 * k, CZ - 7 + 2 * k, L + 8 + 9 * k, 44 - 4 * k, CZ + 7 - 2 * k, "cast") for k in range(3)]
    return out


def inside(hurt):
    """Frames, a lower deck and the far wall of the flooded compartment, seen only through the breach."""
    out = []
    for x in range(872, 1080, 32):
        w = half(x) - 8
        out += [box(x, 8, CZ + w - 6, x + 5, 122, CZ + w - 1, "steel_rivet"), box(x, 116, CZ, x + 5, 122, CZ + w - 4, "steel_rivet")]
    out += [box(864, 40, CZ + 20, 1072, 44, CZ + HALF - 12, "cast_rivet"), box(864, 8, CZ + 16, 1072, 122, CZ + 20, "nv_inside")]
    if hurt:
        rnd = random.Random(3)
        for k in range(26):
            x, y = HOLE_X + rnd.uniform(-52, 46), rnd.uniform(48, 104)
            z = CZ + rnd.uniform(64, 126)
            out.append(box(x, y, z, x + rnd.uniform(3, 26), y + 2.5, z + 3, rnd.choice(("bright", "steel_rivet", "cast")),
                           turn=("z", rnd.uniform(-60, 60), (x, y, z))))
        out += [box(HOLE_X + d, 45, CZ + 70 + d % 17, HOLE_X + d + 3 + d % 5, 46.5, CZ + 76 + d % 17, "ember", glow=True) for d in range(-34, 40, 7)]
    return out


def house(hurt):
    """The long deckhouse amidships that the funnels and boats stand around."""
    out = []
    for x0, x1, high in ((560, 608, 2), (880, 912, 1)):
        for side in (-1, 1):
            z = CZ + side * 56
            for x in range(x0, x1, 16):
                for row in range(high):
                    out.append(box(x, DECK + row * 16, min(z, z - side * 6), x + 16, DECK + row * 16 + 16, max(z, z - side * 6),
                                   tile("upper", half="ab"[(x // 16 + row) % 2])))
                out += [drum("z", (x + 8, DECK + 9, 0), 3.4, tuple(sorted((z, z + side * 1))), "brass", sides=8)]
        out += [box(x, DECK + high * 16, CZ - 60, x + 16, DECK + high * 16 + 4, CZ + 60, "nv_deck") for x in range(x0, x1, 16)]
    # coaling hatches, skylights and bollards along the deck
    for x in (250, 640, 750, 860):
        out += [box(x, DECK, CZ - 18, x + 30, DECK + 6, CZ + 18, "cast_rivet"), box(x + 3, DECK + 6, CZ - 15, x + 27, DECK + 9, CZ + 15, "nv_turret_weld_v_a")]
    for x in (120, 500, 1180, 1500, 1680):
        for side in (-1, 1):
            z = CZ + side * (half(x) - 22)
            out += [drum("y", (x + d, 0, z), 4, (DECK, DECK + 12), "cast", "steel", sides=10) for d in (0, 14)]
            out += [drum("y", (x + d, 0, z), 5, (DECK + 9, DECK + 12), "steel", sides=10) for d in (0, 14)]
    # staff and plain pennant at the stern
    out += [box(30, DECK, CZ - 1.4, 33, DECK + 14, CZ + 1.4, "timber"), box(14, DECK + 6, CZ, 30, DECK + 14, CZ + .8, "red")]
    return out


def sections(hurt):
    """The hull's solids under the names the whole-ship model groups them by, bow (high x) first."""
    def along(s):
        x = (s["box"][0] + s["box"][3]) / 2 if "box" in s else (s["drum"]["at"][0])
        return "舰艏段" if x > 1270 else "舰艉段" if x < 260 else "舰中段"

    out = {}
    put = lambda path, s: out.setdefault(path, []).append(s)
    for side, board in ((-1, "左舷"), (1, "右舷")):
        for s in plates(side, hurt):
            tex = s["tex"]["all"]
            kind = "钢板" if tex.startswith("rig_nv_") else "装甲带螺栓" if tex == "rig_steel" else "护木舷缘和栏杆"
            if kind == "钢板" and not hurt:  # the inner face looks into the closed hull
                s["hide"] = ["north" if side > 0 else "south"]
            put(f"船壳/{board}/{along(s)}/{kind}", s)
        for s in portholes(side, hurt):
            put(f"船壳/{board}/{along(s)}/舷窗", s)
    for s in deck(hurt):
        put(f"甲板/{along(s)}", s)
    for s in ends():
        put("舰艏柱和舰艉板", s)
    if hurt:  # only the breach shows the inside
        out["破口内的船舱"] = inside(hurt)
    out["甲板室和甲板杂件"] = house(hurt)
    return sorted(out.items(), key=lambda kv: kv[0].split("/")[0])


def hull(hurt=False):
    solids = [s for side in (-1, 1) for s in plates(side, hurt) + portholes(side, hurt)]
    solids += deck(hurt) + ends() + inside(hurt) + house(hurt)
    smoke = []
    if hurt:
        smoke = puffs((HOLE_X - 20, 140, CZ + 56), 190, 16, 9, 9, tex="smoke", drift=(-200, -20))
        smoke += puffs((HOLE_X + 26, 136, CZ + 40), 130, 10, 7, 7, tex="smoke", drift=(-120, -30))
    return rig((119, 10, 18), group(solids), smoke)


RIGS = {"naval_hull": hull, "naval_hull_hit": lambda: hull(True)}
