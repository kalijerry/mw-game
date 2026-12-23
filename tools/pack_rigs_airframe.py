"""The bays of the aircraft plant that hold a whole airframe: paint house, joining stand, final assembly and the engine
test stand. The biplane is drawn to the size of the one that leaves the plant: 19 blocks across, 15 long, 6 high."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]
# Fuselage from the nose back: start, end, half width, belly and back above the ground.
HULL = ((8, 14, 15, 22, 46), (14, 50, 20, 15, 52), (50, 112, 21, 13, 50), (112, 142, 17, 17, 50), (142, 176, 13, 23, 50), (176, 210, 9, 29, 50), (210, 236, 6, 33, 50))


def hull(x, y, z, skin, nose, axis="z", parts=HULL, gap=0):
    """The bare fuselage with its nose at `z`, pointing north; with `axis="x"` the nose is at `x`, pointing west."""
    out = []
    for n, (a, b, h, lo, hi) in enumerate(parts):
        tex = nose if a < 50 else skin
        a, b = a + gap * n, b + gap * n
        out += [box(x - h, y + lo + 3, z + a, x + h, y + hi - 3, z + b, tex), box(x - h + 4, y + lo, z + a, x + h - 4, y + hi, z + b, tex)] if axis == "z" else \
               [box(x + a, y + lo + 3, z - h, x + b, y + hi - 3, z + h, tex), box(x + a, y + lo, z - h + 4, x + b, y + hi, z + h - 4, tex)]
    return out


def cockpit(x, y, z):
    return [box(x - 9, y + 50, z + 66, x + 9, y + 50.4, z + 90, "graphite"), box(x - 9, y + 50, z + 61, x + 9, y + 61, z + 63, "cyan"), box(x - 6, y + 50, z + 90, x + 6, y + 59, z + 126, "white")]


def wings(x, y, z, lower=True, upper=True):
    out = []
    for f in (-1, 1):
        side = lambda a, b, lo, hi, c, d, tex: box(min(x + f * a, x + f * b), y + lo, z + c, max(x + f * a, x + f * b), y + hi, z + d, tex)
        if lower:
            out += [side(20, 140, 17, 21, 44, 92, "white"), side(140, 151, 17, 21, 46, 90, "red"), side(60, 136, 17.6, 20.4, 92, 96, "bright")]
        if upper:
            out += [side(0, 140, 80, 84, 36, 84, "white"), side(140, 151, 80, 84, 38, 82, "red"), side(60, 136, 80.6, 83.4, 84, 88, "bright"), *[side(a, a + 3, 21, 80, c, c + 4, "steel") for a in (44, 108) for c in (46, 76)], side(10, 12, 50, 80, 50, 53, "steel")]
    return out


def tail(x, y, z):
    return [box(x - 52, y + 43, z + 204, x + 52, y + 46, z + 238, "white"), *[box(min(x + f * 52, x + f * 58), y + 43, z + 206, max(x + f * 52, x + f * 58), y + 46, z + 236, "red") for f in (-1, 1)],
            box(x - 1.6, y + 50, z + 200, x + 1.6, y + 70, z + 240, "red"), box(x - 1.6, y + 70, z + 208, x + 1.6, y + 88, z + 238, "red")]


def gear(x, y, z):
    return [*[s for f in (-1, 1) for s in (drum("x", (0, y + 9, z + 98), 9, tuple(sorted((x + f * 28, x + f * 34))), "graphite", "bright", sides=16), box(min(x + f * 14, x + f * 28), y + 9, z + 96, max(x + f * 14, x + f * 28), y + 14, z + 100, "steel"))],
            drum("x", (0, y + 7, z + 26), 7, (x - 3, x + 3), "graphite", "bright", sides=14), box(x - 4.6, y + 7, z + 24.6, x - 3.2, y + 18, z + 27.4, "steel"), box(x + 3.2, y + 7, z + 24.6, x + 4.6, y + 18, z + 27.4, "steel")]


def screw(x, y, z):
    at = (x, y + 34, z)
    return [drum("z", at, 5, (z + 1, z + 8), "bright", sides=14), box(x - 3, y + 6, z + 3, x + 3, y + 62, z + 5, "steel", turn=("z", 20, at)), *[box(x - 3.1, a, z + 2.9, x + 3.1, a + 5, z + 5.1, "lamp_amber", turn=("z", 20, at)) for a in (y + 6, y + 57)]]


def sprayer():
    """A fuselage in a lit paint house; lances sweep along it and bare metal turns white. 16 x 7 x 7."""
    w, d, y, z, t = 256, 112, 14, 60, 16.0
    solids = [box(0, 0, 0, w, 3, d, "graphite"), *[box(x, 3, z - 14, x + 8, y + h, z + 14, "gray") for x, h in ((34, 15), (92, 13), (170, 25))], box(0, 3, d - 6, w, 106, d, "white"), box(0, 106, 6, w, d, d, "white"),
              *[box(x, 3, 6, x + 5, 106, 12, "white") for x in (0, 125, w - 5)], box(0, 94, 6, w, 106, 10, "white"), *[box(12, 104, s, w - 12, 106, s + 5, "light", glow=True) for s in (26, 82)],
              *[box(x, 40, d - 7, x + 30, 76, d - 6, "vent_white") for x in range(12, 230, 40)], box(5, 3, 8, w - 5, 3.3, 10, "hazard")]
    at = (128, y + 34, z)
    raw = group(hull(8, y, z, "bright", "bright", "x"), shown(at, t, 0, 8), when=RUN)
    done = [group(hull(8, y, z, "white", "red", "x"), shown(at, t, 8, t), when=RUN), group(hull(8, y, z, "white", "red", "x"), when=STILL)]
    moving = []
    for k, (c, f) in enumerate(((20, 1), (100, -1))):
        solids += [box(6, 3, c - 3, w - 6, 8, c + 3, "gray"), box(6, 8, c - 1, w - 6, 9, c + 1, "bright")]
        ride = slide((1, 0, 0), curve(t, [(0, 0), (7.6, 214), (t, 0)], ease=True))
        lo, hi = sorted((c + f * 3, c + f * 9))
        moving.append(group([box(14, 9, c - 5, 28, 20, c + 5, "lamp_amber"), box(18, 20, c - 3, 24, 66, c + 3, "gray"), *[box(20, h, lo, 22, h + 2, hi, "bright") for h in (36, 48, 60)]], ride))
        moving += [group([box(20 - n, h - n, c + f * (10 + 2.4 * n) - 1, 22 + n, h + 2 + n, c + f * (10 + 2.4 * n) + 1, "puff")], shown((21, h, c + f * 12), 1.0, .1 * n, .5 + .1 * n), shown((21, h, c + f * 12), t, .2, 7.6), ride, when=RUN) for h in (36, 48, 60) for n in range(3)]
    return rig((16, 7, 7), group(solids), raw, done, moving, puffs((236, 110, 90), 1.8, 3, 4, 2, "puff", (1, 0)), lamp(8, 106, 9))


def joiner():
    """Fuselage sections on rail cradles close up into one body under a ring of drill heads. 17 x 7 x 6."""
    w, d, y, z, t = 272, 96, 12, 50, 14.0
    solids = [box(0, 0, 0, w, 3, d, "graphite"), *[box(0, 3, s, w, 6, s + 4, "steel") for s in (34, 62)], box(0, 3, 2, w, 3.3, 5, "hazard"), *[box(x, 3, d - 6, x + 6, 112, d, "lamp_amber") for x in (0, 133, w - 6)],
              box(0, 104, d - 8, w, 112, d, "lamp_amber"), *[box(x, 104, 2, x + 6, 112, d - 8, "lamp_amber") for x in (0, 133, w - 6)], *[box(x, 3, 2, x + 6, 104, 8, "lamp_amber") for x in (0, w - 6)], box(0, 104, 2, w, 110, 8, "white"),
              *[box(10, 102.6, s, w - 10, 104, s + 5, "light", glow=True) for s in (28, 68)], box(20, 3, 80, 60, 38, 90, "gray"), box(30, 20, 79.4, 50, 34, 80, "screen", glow=True), box(200, 3, 78, 250, 24, 90, "gray")]
    groups = []
    for n, (a, b) in enumerate(((0, 2), (2, 4), (4, 7))):
        part = HULL[a:b]
        lo = part[0][0]
        solid = hull(10, y, z, "white", "red", "x", part) + [s for q in (part[0], part[-1]) for s in (box(10 + q[0] + 4, 6, z - 16, 10 + q[0] + 12, y + q[3] + 1, z + 16, "gray"),)]
        gap = 10 * n
        close = slide((1, 0, 0), curve(t, [(0, gap), (4, 0), (12, 0), (13, gap), (t, gap)], ease=True))
        groups += [group(solid, close, when=RUN), group(solid, slide((1, 0, 0), curve(1, [(0, gap), (1, gap)])), when=STILL)]
    ring = [drum("x", (0, y + 32, z), 34, (54, 62), "white", hollow=28, sides=24), *[box(55, y + 60, z - 4, 61, y + 68, z + 4, "copper", turn=("x", a, (0, y + 32, z))) for a in (0, 90, 270)], box(54, 6, z - 26, 62, y + 4, z + 26, "white")]
    walk = slide((1, 0, 0), curve(t, [(0, 0), (4, 0), (5, 0), (7, 0), (8.4, 92), (11, 92), (12.6, 0), (t, 0)], ease=True))
    glint = [dict(g, ops=[*g["ops"], shown((60, y + 60, z), t, 4.6, 11.4), walk]) for g in sparks((60, y + 54, z), .8, .1, 8, count=6, life=.4, up=4)]
    return rig((17, 7, 6), group(solids), groups, group(ring, walk), glint, lamp(136, 112, 90))


def crane_bay(w, h, d):
    """Floor marks, four posts and the girders over a bay that holds a plane."""
    return [box(0, 0, 0, w, 1.6, d, "gray"), *[box(a, 1.6, 0, a + 2, 2, d, "lamp_amber") for a in (2, w - 4)], *[box(x, 1.6, z, x + 7, h - 8, z + 7, "white") for x in (0, w - 7) for z in (0, d - 7)],
            *[box(x, h - 8, 0, x + 7, h, d, "white") for x in (0, w - 7)], *[box(x + 2, h - 10, 8, x + 5, h - 8, d - 8, "bright") for x in (0, w - 7)], box(0, h - 8, d - 7, w, h, d, "white")]


def final():
    """A biplane on its wheels while the crane lowers the upper wing onto its struts; stairs and tool carts stand around. 20 x 9 x 16."""
    w, h, d, t = 320, 144, 256, 18.0
    x, y, z = 160, 1.6, 8
    solids = crane_bay(w, h, d) + hull(x, y, z, "white", "red") + cockpit(x, y, z) + wings(x, y, z, upper=False) + tail(x, y, z) + gear(x, y, z) + screw(x, y, z)
    solids += [s for f in (-1, 1) for a in (44, 108) for c in (46, 76) for s in (box(min(x + f * a, x + f * (a + 3)), y + 21, z + c, max(x + f * a, x + f * (a + 3)), y + 80, z + c + 4, "steel"),)]
    # steps up to the wing root, tool carts, parts racks along the wall
    solids += [*[box(188, 1.6, 112 + 10 * n, 208, 7 + 5 * (3 - n), 122 + 10 * n, "lamp_amber") for n in range(4)], *[s for a in (40, 262) for s in (box(a, 1.6, 150, a + 22, 18, 164, "red"), box(a, 18, 150, a + 22, 19.4, 164, "bright"))],
               *[box(a, 1.6, 226, a + 50, 60, 246, "gray") for a in (14, 256)], *[box(a + 2, q, 225.4, a + 48, q + 10, 226, "vent") for a in (14, 256) for q in (8, 24, 40)], *console(74, 24, 226)]
    lift = slide((0, 1, 0), curve(t, [(0, 34), (3, 34), (9, 0), (t, 0)], ease=True))
    hook = slide((0, 1, 0), curve(t, [(0, 34), (3, 34), (9, 0), (12, 0), (16, 34), (t, 34)], ease=True))
    top = [s for f in (-1, 1) for s in (box(min(x, x + f * 140), y + 80, z + 36, max(x, x + f * 140), y + 84, z + 84, "white"), box(min(x + f * 140, x + f * 151), y + 80, z + 38, max(x + f * 140, x + f * 151), y + 84, z + 82, "red"))]
    beam = [box(x - 90, y + 96, z + 57, x + 90, y + 100, z + 63, "lamp_amber"), *[box(x + a, y + 84, z + 59, x + a + 1.4, y + 97, z + 61, "graphite") for a in (-88, 86)]]
    girder = [box(7, h - 10, z + 54, w - 7, h - 4, z + 66, "lamp_amber")]
    glint = [g for a in (-109, 109) for g in sparks((x + a, y + 80, z + 78), 1.1, .1, 8, count=5, life=.4, up=4)]
    return rig((20, 9, 16), group(solids + girder), group(top, shown((x, y + 82, z + 60), t, .3, 17.6), lift, when=RUN), group(top, when=STILL), group(beam, hook), glint, lamp(4, h, 4))


def test_stand():
    """A finished biplane chained by the tail in front of a blast wall, engine running up. 20 x 8 x 18."""
    w, h, d = 320, 128, 288
    x, y, z = 160, 2, 8
    solids = [box(0, 0, 0, w, 2, d, "gray"), *[box(0, 2, a, w, 2.3, a + 3, "hazard") for a in (2, 252)], *[box(a, 2, 262, a + 40, h - 14 + 14 * (a % 80 == 0), 274, "white") for a in range(0, w, 40)], *[box(a, 2, 274, a + 6, 100, d, "steel_rivet") for a in range(17, w, 40)],
              *[box(4, q, 261, w - 4, q + 3, 262, "vent") for q in range(14, 108, 12)]]
    solids += hull(x, y, z, "white", "red") + cockpit(x, y, z) + wings(x, y, z) + tail(x, y, z) + gear(x, y, z)
    solids += [box(x - 5, 2, 254, x + 5, 12, 261, "lamp_amber"), box(x - 1, 9, 240, x + 1, 11, 256, "graphite"), *[box(x + f * 31 - 5, 2, a, x + f * 31 + 5, 8, a + 6, "lamp_amber") for f in (-1, 1) for a in (90, 118)],
               box(14, 2, 200, 44, 44, 222, "white"), box(18, 26, 199.4, 40, 40, 200, "screen", glow=True), box(270, 2, 196, 306, 30, 226, "red"), drum("x", (0, 38, 211), 8, (272, 304), "red", "bright", sides=16)]
    at = (x, y + 34, 0)
    blade = screw(x, y, z)
    disc = group([drum("z", at, 28, (z + 3.4, z + 4.4), "puff", hollow=26.6, sides=24)], when=RUN)
    smoke = [p for f in (-1, 1) for p in puffs((x + f * 23, y + 24, z + 56), 8, 3, 1.6, 2, "puff", (f * 3, 40))]
    return rig((20, 8, 18), group(solids), group(blade, spin("z", at, .36), when=RUN), group(blade, when=STILL), disc, smoke, lamp(29, 44, 211))


RIGS = {"air_sprayer": sprayer, "air_joiner": joiner, "air_final": final, "air_test_stand": test_stand}
BLOCKS = {f"{k}_t4": k for k in RIGS}
CELLS = "shape"
