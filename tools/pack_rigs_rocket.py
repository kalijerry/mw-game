"""Stations of the rocket plant, one block to the metre: tank welder, engine bench, hot-fire cell, stage line,
satellite bench, the stacking towers, and the newer line that prints its tanks and refits boosters that flew back.
Switchgear, desks and loading decks are the shared cabinets."""
import math

from pack_rig_kit import box, curve, drum, group, ladder, lamp, puffs, rig, shown, slide, sparks, spin, swell, swing
from pack_rigs_chip import RUN, console
from pack_rocket_parts import CARRIER, REUSED, bell, booster, bells, fairing, lower, sounding, stack, tank, total, upper

STILL = ["idle", "fault"]


def base(w, d, edge="hazard"):
    """The slab a station stands on, with a painted front edge."""
    return [box(0, 0, 0, w, 3, d, "graphite"), box(0, 3, 0, w, 3.6, 3, edge)]


def cradle(x, z, r, top, wide=8):
    """A roller stand under a lying tank whose axis is at height `top`."""
    out = [box(x, 3, z - r - 6, x + wide, 10, z + r + 6, "gray")]
    for s in (-1, 1):
        a, b = z + s * r * .75, top - r * .82
        out += [box(x + 1, 10, a - 4, x + wide - 1, b - 2, a + 4, "lamp_amber"), drum("x", (0, b - 2, a), 4, (x, x + wide), "graphite", "steel", sides=12)]
    return out


def tank_welder():
    """A tank turns on rollers under a welding head that crawls along the seam. 11 x 6 x 6."""
    w, z, y, r = 176, 54, 40, CARRIER
    solids = [*base(w, 96), *cradle(34, z, r, y), *cradle(118, z, r, y), box(8, 3, z - 14, 20, 82, z + 14, "white"), box(156, 3, z - 14, 168, 82, z + 14, "white"), box(6, 80, z - 16, 170, 88, z + 16, "white"), box(5, 84, z - 17, 171, 85.6, z + 17, "lamp_amber"),
              box(24, 3, 80, 152, 40, 95, "white"), *[box(30 + 30 * k, 8, 94.6, 54 + 30 * k, 34, 95.6, "vent_white") for k in range(4)], *[drum("y", (34 + 14 * k, 0, 87), 5, (40, 62), "cyan" if k % 2 else "gray", "steel", sides=12) for k in range(4)], *console(82, 18, 14), box(84, 3, 14, 92, 26, 18, "white"), box(20, 90, z - 2, 156, 94, z + 2, "graphite"), *[box(x, 88, z - 3, x + 4, 96, z + 3, "steel") for x in (20, 88, 152)]]
    turning = group([*stack(tank(r, 112), "x", 32, (0, y, z)), *[box(40 + 24 * k, y + r - .4, z - 1.4, 58 + 24 * k, y + r + .8, z + 1.4, "copper") for k in range(4)]], spin("x", (0, y, z), 12), when=RUN)
    still = group(stack(tank(r, 112), "x", 32, (0, y, z)), when=STILL)
    chuck = [group([drum("x", (0, y, z), 12, (20, 30), "steel", "graphite", sides=6), drum("x", (0, y, z), 9, (146, 156), "steel", "graphite", sides=6)], spin("x", (0, y, z), 12), when=RUN)]
    crawl = slide((1, 0, 0), curve(16, [(0, -42), (13, 42), (15, 42), (16, -42)], ease=True))
    head = [box(80, y + r + 7, z - 8, 96, 80, z + 8, "graphite"), box(85, y + r + 3, z - 3, 91, y + r + 7, z + 3, "steel")]
    arc = group([box(87, y + r, z - 1, 89, y + r + 3, z + 1, "light", glow=True)], swell((88, y + r + 1, z), curve(.3, [(0, 1), (.15, .4), (.3, 1)])), crawl, when=RUN)
    return rig((11, 6, 6), group(solids), turning, still, *chuck, group(head, crawl), arc, sparks((88, y + r + 1, z), .8, .1, 14, up=6), lamp(160, 88, z))


def engine_bench():
    """An engine hangs bell down in a ring while two arms fit its pipes. 6 x 5 x 5."""
    x, z = 48, 44
    solids = [*base(96, 80), *[box(a, 3, b, a + 5, 74, b + 5, "white") for a in (16, 75) for b in (20, 63)], box(14, 70, 18, 82, 76, 70, "white"), drum("y", (x, 0, z), 15, (56, 62), "lamp_amber", hollow=11, sides=20), *[box(a, 57, z - 3, b, 61, z + 3, "lamp_amber") for a, b in ((18, 34), (62, 78))],
              box(4, 3, 64, 92, 30, 79, "white"), *[box(8 + 22 * k, 7, 63.4, 26 + 22 * k, 26, 64.2, "vent_white") for k in range(4)], *[drum("x", (0, 34 + 5 * k, 72), 2, (8, 88), t, sides=10) for k, t in enumerate(("copper", "bright", "cyan"))], *console(42, 17, 10), box(44, 3, 10, 50, 26, 14, "white"), box(24, 3, 28, 72, 6, 60, "gray")]
    engine = stack(bell(34, 14), "y", 14, (x, 0, z)) + [drum("y", (x, 0, z), 8, (48, 66), "steel", "bright", sides=14), drum("x", (0, 54, z - 9), 4, (38, 58), "copper", "steel", sides=12), drum("y", (x + 11, 0, z + 3), 4, (40, 64), "bright", sides=10), drum("y", (x - 11, 0, z + 3), 3, (36, 64), "copper", sides=10)]
    arms = []
    for s in (-1, 1):
        a = x + 36 * s
        solids.append(drum("y", (a, 0, 34), 7, (3, 20), "graphite", "steel", sides=14))
        parts = [box(a - 3, 20, 31, a + 3, 46, 37, "lamp_amber"), box(min(a, a - 22 * s), 43, 31.6, max(a, a - 22 * s), 48, 36.4, "lamp_amber"), box(a - 24 * s - 2, 40, 32, a - 24 * s + 2, 50, 36, "graphite")]
        arms.append(group(parts, swing("y", (a, 0, 34), curve(8, [(0, 0), (2, 24 * s), (3, 24 * s), (5, -70 * s), (6, -70 * s), (8, 0)], ease=True, phase=2 if s > 0 else 0))))
    return rig((6, 5, 5), group(solids + engine), *arms, lamp(86, 76, 24))


def test_stand():
    """Each engine is lit once in a steel frame over a water-cooled bucket. The fire turns and leaves through the back. 8 x 9 x 11."""
    x, z = 64, 58
    solids = [*base(128, 176), box(8, 3, 96, 120, 60, 172, "stone"), box(26, 8, 95, 102, 52, 176, "soot"), box(10, 60, 100, 118, 64, 170, "gray"), *[box(a, 3, b, a + 8, 138, b + 8, "red") for a in (18, 102) for b in (28, 82)], *[box(18, y, b, 110, y + 6, b + 8, "red") for y in (64, 132) for b in (28, 82)], *[box(a, y, 28, a + 8, y + 6, 90, "red") for y in (64, 132) for a in (18, 102)],
              box(14, 98, 24, 114, 101, 94, "graphite"), box(44, 96, 40, 84, 126, 76, "steel"), *[box(13, 101 + h, 23, 115, 102.4 + h, 24.4, "lamp_amber") for h in (8, 16)], # rails down both sides, open on the east where the ladder comes up
              *[box(a, 101 + h, b, a + 1.4, 102.4 + h, c, "lamp_amber") for h in (8, 16) for a, b, c in ((14.6, 24, 94), (112.6, 24, 44), (112.6, 62, 94))],
              # the bucket that turns the fire: a curve made of steps
              *[box(36, 3 + 5 * k, 44 + 7 * k, 92, 8 + 5 * k, 52 + 7 * k + 40 * (k == 0), "bright") for k in range(3)], *[box(a, 3, 40, a + 6, 44, 96, "gray") for a in (30, 92)],
              *[drum("y", (a, 0, 140), 13, (64, 110), t, "white", sides=18) for a, t in ((36, "white"), (90, "cyan"))], *[drum("x", (0, y, 88), 3, (20, 108), t, sides=10) for y, t in ((112, "cyan"), (120, "copper"))], *[drum("z", (a, 104, 0), 3, (90, 130), t, sides=10) for a, t in ((36, "copper"), (90, "cyan"))],
              *ladder(114, 46.3, 3, 101, axis="z"), *console(20, 18, 14), box(18, 3, 14, 34, 28, 20, "white")]
    engine = stack(bell(34, 14), "y", 62, (x, 0, z))
    fire = [group([drum("y", (x, 0, z), r * (1 - .1 * k), (62 - long * (k + 1) / 4, 62 - long * k / 4), tex, sides=12, glow=True) for k in range(4)], swell((x, 62, z), curve(t, [(0, 1), (t / 2, .85), (t, 1)])), when=RUN) for r, long, tex, t in ((8, 26, "light", .21), (12, 48, "hot", .27), (15, 56, "ember", .33))]
    away = [group([box(40, 14, 96, 88, 40, 175, "ember", glow=True)], swell((64, 24, 96), curve(.4, [(0, 1), (.2, .88), (.4, 1)])), when=RUN)]
    steam = puffs((64, 34, 176), 26, 5, 2, 12, "puff", (0, 70))
    return rig((8, 9, 11), group(solids + engine), *fire, *away, steam, lamp(112, 138, 32))


def stage_line():
    """Two tanks and an engine section close up along a rail and are joined. 26 x 6 x 6."""
    w, z, y, r = 416, 52, 42, CARRIER
    solids = [*base(w, 96), *[box(12, 3, z + s * 22 - 2, w - 12, 6, z + s * 22 + 2, "bright") for s in (-1, 1)], *[s for x in (60, 122, 220, 282) for s in cradle(x, z, r, y)], *[box(x, 3, 84, x + 8, 90, 92, "white") for x in (24, 200, 384)], box(20, 82, 78, 396, 90, 94, "white"), box(20, 85, 77.4, 396, 86.6, 78, "cyan", glow=True),
              box(196, 82, z - 34, 212, 90, 80, "white"), drum("x", (0, y, z), 36, (198, 210), "lamp_amber", "white", hollow=29, sides=28), box(198, 3, z - 14, 210, 8, z + 14, "graphite"), *console(190, 20, 12), box(192, 3, 12, 200, 28, 16, "white"), *[box(30 + 60 * k, 8, 88, 70 + 60 * k, 30, 95, "gray") for k in range(6)]]
    near, far = stack(tank(r, 128), "x", 58, (0, y, z)), stack([(4, r + .5, "red"), *tank(r, 128)[2:]], "x", 206, (0, y, z))
    join = slide((1, 0, 0), curve(24, [(0, -40), (8, 14), (20, 14), (22, 14), (24, -40)], ease=True))
    skirt = bells(1, 0, 34, 15, "x", 360, (0, y, z)) + stack([(12, r, "graphite")], "x", 348, (0, y, z)) + cradle(352, z, r, y, 6)
    ring = group([box(200, y + 28, z - 3, 208, y + 34, z + 3, "graphite"), box(202, y + 25, z - 1, 206, y + 28, z + 1, "light", glow=True)], spin("x", (0, y, z), 4), when=RUN)
    return rig((26, 6, 6), group(solids + far + skirt), group(near, join), ring, lamp(204, 90, z))


def sounding_bench():
    """A small rocket lies on three yokes while its fins are fitted. 13 x 4 x 4."""
    z, y = 34, 34
    solids = [*base(208, 64), *[s for x in (40, 96, 150) for s in (box(x, 3, z - 4, x + 5, y - 8, z + 4, "white"), box(x - 1, y - 12, z - 12, x + 6, y - 8, z + 12, "lamp_amber"), box(x - 1, y - 8, z - 12, x + 6, y, z - 10, "lamp_amber"), box(x - 1, y - 8, z + 10, x + 6, y, z + 12, "lamp_amber"))],
              box(8, 3, 52, 200, 14, 63, "white"), box(8, 14, 60, 200, 50, 63, "gray"), *[box(14 + 26 * k, 22 + 8 * (k % 2), 59, 32 + 26 * k, 25 + 8 * (k % 2), 60, "bright" if k % 3 else "lamp_amber") for k in range(7)], box(8, 58, 40, 200, 62, 63, "white"), box(12, 57, 42, 196, 58, 48, "light", glow=True), *[box(x, 50, 59, x + 4, 58, 63, "white") for x in (8, 102, 196)], *console(120, 17, 14), box(122, 3, 14, 128, 26, 17, "white")]
    turn = group([box(22, y + 23, z - 1, 34, y + 25, z + 1, "spark", glow=True)], swell((28, y + 24, z), curve(.5, [(0, 1), (.25, .2), (.5, 1)])), when=RUN)
    trolley = group([box(60, 3, 4, 84, 12, 12, "lamp_amber"), box(62, 12, 5, 82, 13, 11, "gray")], slide((1, 0, 0), curve(16, [(0, 0), (6, 40), (8, 40), (14, 0), (16, 0)], ease=True)))
    return rig((13, 4, 4), group(solids + sounding("x", 14, (0, y, z))), turn, trolley, lamp(190, 62, 50))


def sat_bench():
    """A satellite on a turntable opens its sun wings under a lamp frame, then folds them. 7 x 6 x 6."""
    x, z = 56, 52
    solids = [*base(112, 96, "cyan"), *[box(a, 3, 84, a + 6, 92, 90, "white") for a in (6, 100)], box(4, 86, 30, 108, 92, 92, "white"), box(10, 85, 36, 102, 86, 80, "light", glow=True), box(4, 3, 84, 108, 40, 95, "white"), *[box(10 + 24 * k, 10, 83.4, 30 + 24 * k, 34, 84.2, "vent_white") for k in range(4)], drum("y", (x, 0, z), 18, (3, 12), "white", "steel", sides=24), *console(6, 18, 16), box(8, 3, 16, 15, 26, 20, "white")]
    turn = spin("y", (x, 0, z), 24)
    core = [box(x - 9, 14, z - 9, x + 9, 44, z + 9, "brass"), box(x - 10, 26, z - 10, x + 10, 28, z + 10, "graphite"), drum("y", (x, 0, z), 7, (12, 14), "steel", sides=12), drum("y", (x, 0, z), 10, (44, 47), "white", sides=16), drum("y", (x, 0, z), 2, (47, 58), "bright", sides=8), drum("y", (x, 0, z), 6, (56, 58), "white", sides=12)]
    wings = []
    for s in (-1, 1):
        for k in range(3):
            a, b = x + s * (10 + 10 * k), x + s * (19 + 10 * k)
            fold = slide((-s, 0, 0), curve(24, [(0, 9.4 * k), (4, 9.4 * k), (9, 0), (17, 0), (22, 9.4 * k), (24, 9.4 * k)], ease=True))
            wings.append(group([box(min(a, b), 18, z - .8 - .5 * k, max(a, b), 40, z + .2 - .5 * k, "violet"), box(min(a, b), 28.6, z - 1 - .5 * k, max(a, b), 29.4, z + .4 - .5 * k, "bright")], fold, turn))
    return rig((7, 6, 6), group(solids), group(core, turn), *wings, lamp(104, 92, 40))


def propellant_rack():
    """Cold tanks at the back fill a row of insulated flasks. 6 x 5 x 5."""
    solids = [*base(96, 80), *[drum("y", (x, 0, 58), 15, (8, 66), t, "white", sides=20) for x, t in ((22, "white"), (74, "cyan"))], *[drum("y", (x, 0, 58), 16, (y, y + 3), "steel_rivet", sides=20) for x in (22, 74) for y in (18, 54)], *[box(x - 14, 3, 46, x + 14, 8, 72, "gray") for x in (22, 74)], *[drum("y", (x, 0, 58), 5, (66, 76), "bright", sides=12) for x in (22, 74)],
              drum("x", (0, 74, 58), 2.4, (22, 74), "copper", sides=10), drum("x", (0, 40, 34), 3, (8, 88), "bright", sides=12), *[drum("z", (x, 40, 0), 2.4, (34, 46), "bright", sides=10) for x in (22, 74)], box(6, 3, 14, 90, 9, 38, "steel"), *console(44, 46, 34), box(44, 40, 34, 56, 58, 38, "white")]
    solids += [s for k in range(5) for s in (drum("y", (15 + 16.5 * k, 0, 25), 6, (9, 28), "white", "cyan", sides=14), drum("y", (15 + 16.5 * k, 0, 25), 2, (28, 32), "bright", sides=8))]
    nozzles = [group([drum("y", (15 + 16.5 * k, 0, 25), 2.6, (32, 38), "copper", sides=8), box(14 + 16.5 * k, 36, 25, 16 + 16.5 * k, 39, 34, "copper")], slide((0, 1, 0), curve(4, [(0, 4), (.8, 0), (3, 0), (4, 4)], ease=True, phase=.5 * k))) for k in range(5)]
    return rig((6, 5, 5), group(solids), *nozzles, *puffs((48, 30, 22), 10, 4, 2, 3, "puff", (0, -8)), lamp(88, 9, 18))


def stacking(w, d, trim, lifts, foot, seconds):
    """A tower open to the front. `foot` stands in it all the time; each of `lifts` is brought in from the front in turn and
    set on top. `lifts` are `(solids, how far it starts below its place)`, drawn where they end up."""
    x, z, h = 8 * w, 8 * d - 8, 512
    W, D = 16 * w, 16 * d
    solids = [box(0, 0, 0, W, 3, D, "graphite"), box(0, 3, 0, W, 3.6, 3, "hazard"), drum("y", (x, 0, z), 34, (3, 14), "lamp_amber", hollow=26, sides=24)]
    solids += [box(a, 3, b, a + 10, 500, b + 10, "white") for a in (0, W - 10) for b in (4, D - 14)] + [box(0, 3, D - 8, W, 500, D - 4, "gray")]
    solids += [box(a, y, 4, a + 6, y + 6, D - 4, trim) for a in (2, W - 8) for y in range(60, 500, 62)] + [box(0, y, D - 4, W, y + 6, D, trim) for y in range(60, 500, 62)]
    solids += [box(20 + 40 * k, 20 + 62 * n, D - 8.6, 48 + 40 * k, 52 + 62 * n, D - 8, "vent_white") for n in range(7) for k in range(int((W - 30) // 40))]
    # Work decks wrap the rocket on three sides; the front stays clear for what is being lifted.
    # A hatch in the east deck lets the ladder at the back run up to the highest one.
    for y in range(66, 480, 62):
        solids += [box(10, y, 34, x - 32, y + 2, D - 8, "steel"), *[box(a, y, b, W - 10, y + 2, c, "steel") for a, b, c in ((x + 32, 34, D - 31), (x + 32, D - 20, D - 8))], box(x + 32, y, D - 31, W - 28, y + 2, D - 20, "steel"), box(x - 32, y, z + 32, x + 32, y + 2, D - 8, "steel")]
        solids += [box(a, y + k, 34, a + 1.4, y + k + 1.4, D - 8, "lamp_amber") for a in (x - 34, x + 33) for k in (8, 16)]
    solids += [box(0, 500, 0, W, 508, D, "white"), box(6, 508, 20, W - 6, h, D - 20, "graphite"), *[box(a, 492, 0, a + 6, 500, D, "steel") for a in (x - 20, x + 14)], *console(12, 18, 10), box(12, 3, 10, 20, 26, 14, "white"), *ladder(W - 26, D - 20, 3, 440)]
    out, share = [], seconds / (len(lifts) + 1)
    for n, (parts, up) in enumerate(lifts):
        t0, t1 = share * n + .2, share * (n + 1)
        top = max(s["drum"]["span"][1] for s in parts if s["drum"]["axis"] == "y")
        rise = slide((0, 1, 0), curve(seconds, [(0, -up), (t0, -up), (t0 + share * .5, 8), (t0 + share * .75, 8), (t1, 0), (seconds, 0)], ease=True))
        go = slide((0, 0, 1), curve(seconds, [(0, 36 - z), (t0 + share * .5, 36 - z), (t0 + share * .75, 0), (seconds, 0)], ease=True))
        seen = shown((x, top - 20, z), seconds, t0, seconds - .3)
        out.append(group(parts, seen, rise, go, when=RUN))
        out.append(group([box(x - 1, top + 10, z - 1, x + 1, top + 34, z + 1, "graphite"), box(x - 14, top + 4, z - 3, x + 14, top + 10, z + 3, "lamp_amber")], shown((x, top + 8, z), seconds, t0, t1), rise, go, when=RUN))
    trolley = group([box(x - 22, 484, z - 10, x + 22, 492, z + 10, trim)], slide((0, 0, 1), curve(share, [(0, 36 - z), (share * .5 + .2, 36 - z), (share * .75 + .2, 0), (share * .98, 0), (share, 36 - z)], ease=True)))
    return rig((w, 32, d), group(solids + foot), *out, trolley, lamp(W - 14, 3, 8))


def stack_tower():
    """Upper stage, then fairing, set on the first stage of the one-way carrier. 11 x 32 x 11."""
    at = (88, 0, 80)
    first = bells(5, 14, 16, 7, "y", 6, at) + stack(lower(), "y", 20, at)
    y = 20 + total(lower())
    second = stack(upper(), "y", y, at)
    nose = stack(fairing(), "y", y + total(upper()), at)
    return stacking(11, 11, "red", [(second, y - 6), (nose, y + total(upper()) - 6)], first, 60)


def stack_tower_quick():
    """The booster that came back takes one ready-made top. 12 x 32 x 11."""
    at = (96, 0, 80)
    top = [(6, REUSED - 2, "graphite"), (58, REUSED, "white"), (4, REUSED + .5, "cyan"), (6, REUSED - 1, "gray"), (54, REUSED + 2, "white"), (3, REUSED + 2.4, "cyan"), (12, REUSED, "white"), (12, REUSED * .8, "white"), (10, REUSED * .5, "white"), (6, REUSED * .2, "cyan")]
    return stacking(12, 11, "cyan", [(stack(top, "y", 248, at), 240)], booster("y", 6, at), 40)


def tank_printer():
    """A turntable and three glowing heads lay a tank down ring by ring. 8 x 10 x 8."""
    x, z, r = 64, 66, REUSED
    solids = [*base(128, 128, "cyan"), drum("y", (x, 0, z), 40, (3, 14), "white", "steel", sides=28), *[box(a, 3, b, a + 10, 150, b + 10, "white") for a in (6, 112) for b in (12, 108)], *[box(6, y, b, 122, y + 10, b + 10, "white") for y in (140,) for b in (12, 108)], *[box(a, 140, 12, a + 10, 150, 118, "white") for a in (6, 112)], box(18, 150, 24, 110, 158, 106, "graphite"), box(4, 144, 11.4, 124, 145.6, 12, "cyan", glow=True),
              *[drum("y", (a, 0, 118), 8, (3, 96), t, "white", sides=16) for a, t in ((36, "bright"), (64, "gray"), (92, "bright"))], *[drum("y", (a, 0, 118), 2, (96, 140), "steel", sides=8) for a in (36, 64, 92)], *console(84, 20, 14), box(86, 3, 14, 94, 28, 18, "white")]
    turn = spin("y", (x, 0, z), 6)
    rings = [group([drum("y", (x, 0, z), r, (14 + 12 * k, 26 + 12 * k), "bright" if k % 2 else "steel", hollow=r - 3, sides=24)], shown((x, 20 + 12 * k, z), 24, 2.4 * k + .3, 23.6), turn, when=RUN) for k in range(9)]
    rest = group([drum("y", (x, 0, z), r, (14, 62), "bright", hollow=r - 3, sides=24)], when=STILL)
    up = slide((0, 1, 0), curve(24, [(0, 0), (22, 108), (24, 0)]))
    heads = []
    for n in range(3):
        a = math.tau * n / 3 - math.pi / 2
        hx, hz = x + (r - 1.5) * math.cos(a), z + (r - 1.5) * math.sin(a)
        heads += [group([drum("y", (hx, 0, hz), 3.4, (19, 30), "graphite", "copper", sides=10), box(min(hx, x) - 1, 28, min(hz, z) - 1, max(hx, x) + 1, 31, max(hz, z) + 1, "lamp_amber") if n else box(x - 2, 28, hz, x + 2, 31, z, "lamp_amber")], up), group([drum("y", (hx, 0, hz), 2.4, (14, 19), "hot", sides=8, glow=True)], up, when=RUN)]
    return rig((8, 10, 8), group(solids), *rings, rest, *heads, lamp(116, 150, 20))


def lying(used, legs_note):
    """A bay where a booster lies on two yokes: new ones get their legs and engines, used ones are washed and refitted. 21 x 7 x 7."""
    def make():
        w, z, y, r = 336, 58, 50, REUSED
        solids = [*base(w, 112, legs_note), *cradle(90, z, r, y, 10), *cradle(226, z, r, y, 10), *[box(x, 3, 98, x + 8, 104, 106, "white") for x in (12, 164, 316)], box(8, 100, 92, 328, 108, 108, "white"), box(8, 103, 91.4, 328, 104.6, 92, "cyan", glow=True), *[box(24 + 50 * k, 3, 98, 62 + 50 * k, 26, 111, "gray" if k % 2 else "white") for k in range(6)], *console(150, 20, 12), box(152, 3, 12, 160, 28, 16, "white")]
        body = booster("x", 36, (0, y, z), used=used)
        hoop = [drum("x", (0, y, z), 41, (60, 72), "white" if used else "lamp_amber", "steel", hollow=34, sides=28), box(60, 3, z - 40, 72, 10, z + 40, "graphite")]
        run = slide((1, 0, 0), curve(48, [(0, 0), (22, 190), (26, 190), (46, 0), (48, 0)], ease=True))
        extra = [group([box(62, y + 30, z - 3, 70, y + 35, z + 3, "graphite"), box(64, y + 27, z - 1, 68, y + 30, z + 1, "cyan" if used else "light", glow=True)], spin("x", (0, y, z), 3), run, when=RUN)]
        if used:
            extra += [dict(g, ops=[*g["ops"], run]) for s in (-1, 1) for g in puffs((66, y, z + 30 * s), 14, 4, 2, 5, "puff", (0, 10 * s))]
        return rig((21, 7, 7), group(solids + body), group(hoop, run), *extra, lamp(168, 108, 100))
    return make


RIGS = {"rk_tank_welder": tank_welder, "rk_engine_bench": engine_bench, "rk_test_stand": test_stand, "rk_stage_line": stage_line, "rk_sounding_bench": sounding_bench, "rk_sat_bench": sat_bench,
        "rk_propellant_rack": propellant_rack, "rk_stack_tower": stack_tower, "rk_tank_printer": tank_printer, "rk_booster_line": lying(False, "hazard"), "rk_refurb": lying(True, "cyan"), "rk_stack_tower_quick": stack_tower_quick}
BLOCKS = {**{f"{k}_t6": k for k in RIGS if k not in ("rk_tank_printer", "rk_booster_line", "rk_refurb", "rk_stack_tower_quick")},
          "rk_tank_printer_t7": "rk_tank_printer", "rk_booster_line_t7": "rk_booster_line", "rk_refurb_t7": "rk_refurb", "rk_stack_tower_t7": "rk_stack_tower_quick"}
CELLS = "shape"
