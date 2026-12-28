"""Look samples of the ironclad's deck gear: funnel, anchor windlass with its anchor, and the conning tower
with bridge and mast. Samples only (no `BLOCKS`)."""
import math

from pack_rig_kit import _shift, box, drum, gear, group, ladder, puffs, rig, ring_rail
from pack_rigs_naval import rivet, tile, wall


def rivet_ring(cx, cz, r, y, count, tex="bright"):
    out = []
    for n in range(count):
        a = math.tau * (n + .5) / count
        x, z = cx + r * math.cos(a), cz + r * math.sin(a)
        out.append(box(x - .9, y - .9, z - .9, x + .9, y + .9, z + .9, tex))
    return out


def cowl(x, z, tall, face):
    """A ventilator: a tube with its mouth turned to the wind, red inside."""
    out = [drum("y", (x, 0, z), 7, (0, tall), "nv_upper_weld_v_b", sides=12), drum("y", (x, 0, z), 11, (tall - 4, tall + 12), "nv_upper_weld_v_b", sides=14),
           drum("z", (x, tall + 5, 0), 10, (z + face * 8, z + face * 16) if face > 0 else (z - 16, z - 8), "nv_upper_weld_h_b", hollow=8, sides=14),
           drum("z", (x, tall + 5, 0), 8, (z + 9, z + 11) if face > 0 else (z - 11, z - 9), "red", sides=14),
           drum("y", (x, 0, z), 9, (0, 3), "graphite", sides=12)]
    return out


def funnel(hurt=False):
    """A tall raked funnel on a riveted casing, with bands, steam pipes, stays and two ventilators."""
    cx, cz, top = 56, 56, 232
    out = [*wall(16, 96, 0, 2, 16, 8, "upper"), *wall(16, 96, 0, 2, 88, 8, "upper")]
    for x in (16, 88):
        out += [box(x, row * 16, 24 + k * 16, x + 8, row * 16 + 16, 40 + k * 16, tile("upper", half="ab"[(k + row) % 2])) for row in range(2) for k in range(4)]
    out += [box(12, 32, 12, 100, 36, 100, "graphite")]
    # the shell in courses, so each joint shows
    for k, (y0, y1) in enumerate(((36, 84), (84, 132), (132, 180), (180, top - 30))):
        out += [drum("y", (cx, 0, cz), 34, (y0, y1), tile("buff", "riv", "v", "ab"[k % 2], "dent" if hurt and k == 1 else None), "soot", sides=20),
                drum("y", (cx, 0, cz), 35.6, (y1 - 3, y1), "steel", sides=20), *rivet_ring(cx, cz, 34.4, y0 + 4, 30), *rivet_ring(cx, cz, 34.4, y1 - 7, 30)]
    out += [drum("y", (cx, 0, cz), 34, (top - 30, top), "graphite", "soot", hollow=28, sides=20), drum("y", (cx, 0, cz), 37, (top - 4, top + 2), "cast_rivet", "graphite", hollow=28, sides=20),
            drum("y", (cx, 0, cz), 28, (top - 26, top - 20), "soot", sides=20), *rivet_ring(cx, cz, 34.4, top - 24, 30, "steel")]
    # steam pipes up the front, with their brass whistle
    for x in (44, 68):
        z = cz - 38
        out += [drum("y", (x, 0, z), 3.2, (36, top - 8), "copper", sides=8), *[box(x - 4, y, z - 4, x + 4, y + 3, z + 6, "graphite") for y in (70, 118, 166, 208)]]
    out += [drum("y", (68, 0, cz - 38), 5, (top - 8, top + 6), "brass", sides=10), drum("y", (68, 0, cz - 38), 6.4, (top + 2, top + 4), "brass", sides=10)]
    # stays from a collar to the casing's corners
    out += [drum("y", (cx, 0, cz), 38, (176, 180), "steel", hollow=33, sides=20)]
    for x, z, px, pz in ((4, cz, cx - 37, cz), (108, cz, cx + 37, cz), (cx, 4, cx, cz - 37), (cx, 108, cx, cz + 37)):
        out.append(_stay((x, 36, z), (px, 178, pz)))
    out += ladder(cz - 7, 90, 36, top - 4, axis="z")
    out += cowl(108, 30, 60, -1) + cowl(108, 82, 48, -1)
    smoke = puffs((cx, top + 6, cz), 120, 16, 8, 11, tex="smoke", drift=(-150, 24)) + puffs((cx + 6, top + 10, cz - 8), 150, 11, 10, 8, tex="smoke", drift=(-120, -10))
    if hurt:
        out += [box(cx - 12, 92, cz + 30, cx + 12, 126, cz + 36, "nv_inside"),
                *[box(cx + x, y, cz + 34, cx + x + w, y + h, cz + 37, tile("buff", half="b", hurt="crack"), turn=(a, d, (cx + x, y, cz + 34)))
                  for x, y, w, h, a, d in ((-18, 90, 9, 30, "y", -40), (11, 96, 9, 26, "y", 38), (-10, 124, 22, 8, "x", -34))]]
        smoke += puffs((cx, 110, cz + 34), 90, 8, 7, 9, tex="smoke", drift=(-60, 26))
    return rig((8, 16, 7), group(out), smoke)


def _stay(a, b):
    """A thin guy between two points that differ along only one of x and z, or nearly so."""
    mid = [(p + q) / 2 for p, q in zip(a, b)]
    long, dx, dz = math.dist(a, b), b[0] - a[0], b[2] - a[2]
    tip = math.degrees(math.atan2(math.hypot(dx, dz), b[1] - a[1]))
    turn = ("z", -math.copysign(tip, dx), tuple(mid)) if abs(dx) >= abs(dz) else ("x", math.copysign(tip, dz), tuple(mid))
    return box(mid[0] - .7, mid[1] - long / 2, mid[2] - .7, mid[0] + .7, mid[1] + long / 2, mid[2] + .7, "graphite", turn=turn)


def chain(x, z0, z1, y):
    """Studded anchor chain lying along z: links flat and on edge by turns."""
    out = []
    for k, z in enumerate(range(int(z0), int(z1) - 7, 6)):
        if k % 2:
            out += [box(x - .9, y, z, x + .9, y + 5, z + 8, "cast")]
        else:
            out += [box(x - 3.2, y + 1.5, z, x - 1.4, y + 3.5, z + 8, "steel"), box(x + 1.4, y + 1.5, z, x + 3.2, y + 3.5, z + 8, "steel"),
                    box(x - 1.4, y + 1.5, z, x + 1.4, y + 3.5, z + 1.8, "steel"), box(x - 1.4, y + 1.5, z + 6.2, x + 1.4, y + 3.5, z + 8, "steel")]
    return out


def windlass():
    """The anchor windlass: two chain wheels on one shaft, spur gears, brake wheels and the cables running forward."""
    out = [box(6, 0, 52, 90, 6, 108, "cast_rivet"), *[rivet(x, 6, z, "+y") for x in range(10, 90, 9) for z in (56, 104)]]
    out += [box(x, 6, 68, x + 8, 34, 92, "nv_turret_riv_v_b") for x in (8, 44, 80)]
    out += [drum("x", (0, 28, 80), 4, (0, 96), "bright", sides=10)]
    for x in (26, 62):
        out += [drum("x", (0, 28, 80), 15, (x, x + 3), "steel", sides=16), drum("x", (0, 28, 80), 10, (x + 3, x + 9), "cast", sides=10),
                drum("x", (0, 28, 80), 15, (x + 9, x + 12), "steel", sides=16), *[box(x + 3, 37, 76, x + 9, 40, 84, "steel", turn=("x", a, (x, 28, 80))) for a in range(0, 360, 60)]]
    out += gear("x", (0, 28, 80), 17, (14, 20), "bronze", teeth=16, tooth=3) + gear("x", (0, 28, 80), 9, (76, 80), "bronze", teeth=10, tooth=2)
    out += [drum("x", (0, 28, 80), 12, (90, 93), "red", hollow=9, sides=16), drum("x", (0, 28, 80), 12, (2, 5), "red", hollow=9, sides=16),
            drum("y", (48, 0, 120), 9, (0, 24), "cast", "brass", sides=14), drum("y", (48, 0, 120), 13, (20, 27), "brass", sides=14)]
    out += [box(48 - 24, 23, 118.6, 72, 25.4, 121.4, "timber", turn=("y", a, (48, 0, 120))) for a in (0, 60, 120)]
    for x in (32, 68):
        out += chain(x, 2, 70, 0) + [box(x - 2, 6 + k * 6, 56 + k * 5, x + 2, 12 + k * 6, 64 + k * 5, "cast") for k in range(3)]
        out += [drum("y", (x, 0, 8), 8, (0, 4), "cast_rivet", "soot", sides=12), box(x - 6, 0, 30, x + 6, 9, 40, "graphite"), box(x - 6, 9, 33, x + 6, 11, 37, "bright")]
    for x in (4, 92):
        out += [drum("y", (x, 0, 24), 5, (0, 15), "cast", sides=10), drum("y", (x, 0, 24), 6.5, (15, 18), "steel", sides=10)]
    return rig((6, 3, 9), group(out))


def anchor():
    """A stocked anchor lying on its bed."""
    out = [box(29, 4, 8, 35, 10, 92, "cast"), drum("y", (32, 0, 98), 8, (4, 9), "steel", hollow=5, sides=12),
           box(6, 4, 78, 58, 9, 83, "timber"), box(5, 3.4, 77, 9, 9.6, 84, "steel"), box(55, 3.4, 77, 59, 9.6, 84, "steel")]
    for side in (-1, 1):
        for k, (dx, dz, deg) in enumerate(((9, 8, 56), (20, 19, 38))):
            out.append(box(32 + side * dx - 3, 4.2, dz - 9 + 6, 32 + side * dx + 3, 9.8, dz + 9 + 6, "cast", turn=("y", side * deg, (32 + side * dx, 0, dz + 6))))
        out.append(box(32 + side * 26 - 7, 4, 24, 32 + side * 26 + 7, 8.6, 37, "cast_rivet", turn=("y", side * 24, (32 + side * 26, 0, 30))))
    out += [box(12, 0, 30, 18, 4, 44, "darkwood"), box(46, 0, 30, 52, 4, 44, "darkwood"), box(24, 0, 72, 40, 4, 80, "darkwood")]
    return rig((4, 1, 7), group(out))


def conning():
    """The armoured conning tower, the open bridge over it and a pole mast with a fighting top."""
    cx, cz = 64, 64
    out = [drum("y", (cx, 0, cz), 40, (0, 44), tile("turret", "riv", "v", "a"), "graphite", sides=18), drum("y", (cx, 0, cz), 42, (0, 6), "graphite", sides=18),
           *rivet_ring(cx, cz, 40.3, 12, 34), *rivet_ring(cx, cz, 40.3, 34, 34), drum("y", (cx, 0, cz), 38, (44, 49), "soot", sides=18),
           drum("y", (cx, 0, cz), 40, (49, 62), tile("turret", "riv", "v", "b"), "graphite", sides=18), drum("y", (cx, 0, cz), 46, (62, 68), "cast_rivet", "graphite", sides=18)]
    out += [box(cx + 39 * math.cos(a) - 2, 44, cz + 39 * math.sin(a) - 2, cx + 39 * math.cos(a) + 2, 49, cz + 39 * math.sin(a) + 2, "steel")
            for a in (math.tau * k / 9 for k in range(9))]
    # bridge deck reaching out to both sides, with its stanchions, rail and canvas screen
    out += [box(x, 80, 24, x + 16, 84, 104, "nv_deck") for x in range(-24, 152, 16)]
    out += [box(x, 0, z, x + 4, 80, z + 4, "steel_rivet") for x in (-20, 144) for z in (30, 92)]
    for z in (24, 102.6):
        out += [box(x, 84, z, x + 1.4, 100, z + 1.4, "brass") for x in range(-24, 153, 22)] + [box(-24, 99, z, 152, 100.4, z + 1.4, "brass")]
    out += [box(x, 84, 23, x + 16, 95, 24, "canvas") for x in range(16, 112, 16)]
    # chart house and searchlights
    out += wall(32, 96, 84, 2, 56, 6, "upper") + wall(32, 96, 84, 2, 96, 6, "upper")
    out += [box(x, 84, 62, x + 6, 116, 96, tile("upper", half="b")) for x in (32, 90)] + [box(28, 116, 52, 100, 121, 106, "nv_deck")]
    out += [box(x, 101, 55, x + 10, 110, 56.6, "cyan") for x in range(37, 92, 14)]
    for x in (-10, 138):
        out += [drum("y", (x, 0, 44), 3, (84, 104), "steel", sides=8), drum("z", (x, 112, 0), 10, (36, 50), "brass", "graphite", sides=14), drum("z", (x, 112, 0), 8, (34.6, 36), "light", sides=14)]
    # mast, yard, fighting top and a plain signal flag
    out += [drum("y", (cx, 0, 90), 6, (121, 300), "nv_buff_weld_v_b", sides=12), drum("y", (cx, 0, 90), 3.4, (300, 380), "timber", sides=8),
            drum("y", (cx, 0, 90), 20, (222, 226), "cast_rivet", "graphite", sides=14), drum("y", (cx, 0, 90), 20, (226, 242), "nv_upper_riv_v_b", hollow=17, sides=14),
            drum("x", (0, 284, 90), 2.4, (-6, 134), "timber", sides=8), drum("y", (cx, 0, 90), 6, (380, 386), "brass", sides=8)]
    out += [_stay((x, 84, z), (cx, 296, 90)) for x, z in ((-20, 90), (148, 90))] + [_stay((cx, 1, 206), (cx, 296, 90))]
    out += [box(cx + 3, 346, 90, cx + 4, 374, 132, "red"), box(cx + 2.8, 354, 100, cx + 4.2, 366, 118, "light")]
    out += ladder(cx - 7, 104, 0, 80, wide=13)
    return rig((12, 25, 13), group([_shift(s, 32) for s in out]))  # the bridge wings reach past the tower


def boat():
    """A ship's boat on two davits."""
    out = [box(10, 16, 10, 22, 19, 86, "darkwood")]
    for side in (-1, 1):
        for k, (z0, z1, w) in enumerate(((4, 20, 8), (20, 40, 13), (40, 60, 14), (60, 76, 13), (76, 92, 9))):
            x = 16 + side * w
            out += [box(x - 1.5, 19, z0, x + 1.5, 30, z1, "nv_upper_weld_h_b"), box(x - 1.8, 30, z0, x + 1.8, 32, z1, "timber")]
            out.append(box(16, 17.6, z0, x, 19, z1, "darkwood") if side > 0 else box(x, 17.6, z0, 16, 19, z1, "darkwood"))
    out += [box(2, 27, z, 30, 29, z + 6, "timber") for z in (30, 56)]
    for z in (16, 80):
        out += [box(0, 0, z, 4, 46, z + 4, "steel_rivet"), box(0, 44, z, 20, 48, z + 4, "steel_rivet"), box(15, 32, z + 1, 16.4, 44, z + 2.4, "canvas")]
    return rig((2, 3, 6), group(out))


RIGS = {"naval_funnel": funnel, "naval_funnel_hit": lambda: funnel(True), "naval_windlass": windlass, "naval_anchor": anchor,
        "naval_conning": conning, "naval_boat": boat}
