"""Metal-working stations of the aircraft plant: skin stretching, barrel riveting, wing and tail jigs, propeller mill,
gyro bench, and the carbon line (carbonizer, fibre placement, autoclave). One block is about a metre. The bays that
hold a whole airframe are in `pack_rigs_airframe`."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin, swing
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]


def barrel(axis, at, r, span, skin, frame="steel", ribs=5):
    """A length of fuselage: an open skin drum with a frame ring standing proud at each rib."""
    a, b = span
    step = (b - a) / ribs
    return [drum(axis, at, r, span, skin, hollow=r - 1.6, sides=20),
            *[drum(axis, at, r + .5, (a + step * n - .8, a + step * n + .8), frame, hollow=r - 3, sides=20) for n in range(ribs + 1)]]


def stretcher():
    """Two jaws pull a sheet tight over a die that rises into it. 7 x 5 x 5."""
    t = 8.0
    solids = [box(0, 0, 0, 112, 4, 80, "graphite"), box(0, 4, 3, 112, 4.4, 6, "hazard"), box(24, 4, 14, 88, 16, 70, "gray"),
              *[box(x, 4, 10, x + 16, 26, 74, "green") for x in (2, 94)], *[box(x, 26, 14, x + 12, 34, 70, "green_rivet") for x in (2, 98)],
              box(0, 4, 74, 112, 72, 80, "white"), box(0, 72, 56, 112, 80, 80, "white"), box(4, 70, 58, 108, 72, 62, "light", glow=True), *console(50, 30, 73)]
    rise = slide((0, 1, 0), curve(t, [(0, 0), (1.5, 0), (4, 9), (6, 9), (7.2, 0), (t, 0)], ease=True))
    die = [box(30, 16, 18, 82, 24, 66, "steel"), box(36, 24, 18, 76, 28, 66, "bright"), *[drum("y", (x, 0, z), 3, (8, 18), "bright", sides=12) for x in (38, 74) for z in (28, 56)]]
    jaws = [group([box(x, 27, 16, x + 12, 40, 68, "lamp_amber"), box(x + 2, 40, 20, x + 10, 43, 64, "graphite")], slide((f, 0, 0), curve(t, [(0, 0), (2, 0), (4, 3), (6, 3), (7.2, 0), (t, 0)], ease=True)))
            for x, f in ((14, -1), (86, 1))]
    flat = group([box(26, 33, 18, 86, 34, 66, "bright")], shown((56, 33, 42), t, .4, 3.4), when=RUN)
    bent = group([box(34, 37, 18, 78, 38, 66, "bright"), *[box(a, 34.6, 18, b, 36.8, 66, "bright") for a, b in ((24, 35), (77, 88))]], shown((56, 37, 42), t, 3.4, 7.2), when=RUN)
    return rig((7, 5, 5), group(solids), group(die, rise), jaws, flat, bent, group([box(26, 33, 18, 86, 34, 66, "bright")], when=STILL), lamp(104, 80, 68))


def riveter():
    """A fuselage barrel turns on rollers inside a C-frame; the ram drives a rivet every beat. 8 x 7 x 7."""
    c, r = (0, 58, 58), 38
    solids = [box(0, 0, 0, 128, 4, 112, "graphite"), box(0, 4, 3, 128, 4.4, 6, "hazard"), *[box(x, 4, 30, x + 10, 14, 86, "gray") for x in (6, 112)],
              *[drum("x", (0, 20, z), 5, (4, 124), "belt", "steel", sides=14) for z in (36, 80)], box(52, 4, 100, 76, 112, 112, "white"), box(52, 100, 44, 76, 112, 112, "white"),
              box(50, 98, 42, 78, 100, 74, "steel_rivet"), box(4, 4, 98, 40, 46, 111, "gray"), box(8, 24, 97.4, 28, 40, 98, "screen", glow=True), box(90, 4, 98, 122, 34, 110, "lamp_amber"),
              *[box(x, 12, 0, x + 1.4, 26, 1.4, "lamp_amber") for x in (2, 40, 86, 124)], *[box(0, 4, z, 2, 26, z + 2, "lamp_amber") for z in (0, 108)], box(0, 25, 0, 128, 26.4, 1.4, "lamp_amber")]
    work = barrel("x", c, r, (8, 120), "bright", "steel", 6) + [box(8, c[1] + r - .4, c[2] - .5, 120, c[1] + r + .7, c[2] + .5, "steel_rivet", turn=("x", a, c)) for a in range(0, 360, 45)]
    beat = 1.0
    ram = group([box(58, 104 - 6, 52, 70, 108, 64, "lamp_amber"), drum("y", (64, 0, 58), 1.6, (97.4, 100), "copper", sides=10)], slide((0, 1, 0), curve(beat, [(0, 0), (.2, -.9), (.3, 0), (beat, 0)])))
    return rig((8, 7, 7), group(solids), group(work, spin("x", c, 24), when=RUN), group(work, when=STILL), ram, sparks((64, 98, 58), beat, .2, 7, count=5, life=.3, up=2), lamp(64, 112, 104))


def wing_jig():
    """A wing lies in its jig, ribs and spars still open at one end; two drill carriages work along it. 12 x 5 x 5."""
    t, w = 10.0, 192
    solids = [box(0, 0, 0, w, 3, 80, "graphite"), box(0, 3, 2, w, 3.3, 5, "hazard"), *[box(x, 3, z, x + 6, 30, z + 6, "lamp_amber") for x in (6, 64, 122, 180) for z in (14, 62)],
              *[box(x, 26, 14, x + 6, 30, 68, "lamp_amber") for x in (6, 64, 122, 180)], *[box(0, 60, z, w, 66, z + 4, "white") for z in (8, 70)], *[box(x, 3, z, x + 5, 80, z + 4, "white") for x in (0, w - 5) for z in (8, 70)],
              box(0, 74, 8, w, 80, 74, "white"), *[box(10, 72.6, z, w - 10, 74, z + 5, "light", glow=True) for z in (24, 52)]]
    wing = [box(8, 30, z, w - 8, 37, z + 2, "steel") for z in (24, 52)] + [box(x, 30.4, 18, x + 1.6, 37, 64, "steel_rivet") for x in range(10, w - 8, 10)]
    wing += [box(8, 30, 18, w - 8, 36, 20, "bright"), box(70, 36.6, 17.4, w - 8, 38, 64.4, "bright"), box(70, 29.4, 17.4, w - 8, 30.6, 64.4, "bright")]
    out = []
    for k, (a, b) in enumerate(((26, 64), (112, 60))):
        run = slide((1, 0, 0), curve(t, [(0, 0), (4, b), (5, b), (9, 0), (t, 0)], ease=True, phase=k * 3))
        out.append(group([box(a, 56, 6, a + 12, 72, 76, "lamp_amber"), box(a + 1, 44, 34, a + 11, 58, 48, "white"), drum("y", (a + 6, 0, 41), 1.2, (38.4, 45), "copper", sides=8)], run))
        out += [dict(g, ops=[*g["ops"], run]) for g in sparks((a + 6, 38.6, 41), .7, .1, 6, count=4, life=.35, up=2)]
    return rig((12, 5, 5), group(solids + wing), out, lamp(8, 80, 40))


def tail_jig():
    """A rudder and a stabilizer pinned on an upright frame, a riveting arm moving over them. 5 x 5 x 4."""
    t = 7.0
    solids = [box(0, 0, 0, 80, 3, 64, "graphite"), box(0, 3, 50, 80, 80, 56, "white"), *[box(x, 3, 44, x + 4, 76, 50, "lamp_amber") for x in (4, 38, 72)], *[box(4, y, 44, 76, y + 3, 50, "lamp_amber") for y in (12, 42, 72)],
              box(4, 3, 8, 26, 28, 22, "gray"), box(7, 16, 7.4, 23, 26, 8, "screen", glow=True), box(50, 3, 6, 78, 20, 24, "gray"), box(52, 20, 8, 76, 21, 22, "bright")]
    skins = [box(10, 16, 40, 36, 38, 43.4, "bright"), box(14, 38, 40, 34, 58, 43.4, "bright"), box(20, 58, 40, 32, 68, 43.4, "bright"), box(44, 18, 40, 72, 66, 43.4, "bright"),
             *[box(x, 18, 39.4, x + 1, 64, 40, "steel_rivet") for x in (46, 54, 62, 70)], *[box(12, y, 39.4, 34, y + 1, 40, "steel_rivet") for y in (20, 30, 42, 52)]]
    go = [slide((1, 0, 0), curve(t, [(0, 0), (2, 0), (3, 34), (6, 34), (t, 0)], ease=True)), slide((0, 1, 0), curve(t, [(0, 0), (2, 24), (3, 24), (5.5, 0), (t, 0)], ease=True))]
    arm = group([box(18, 24, 28, 28, 34, 36, "lamp_amber"), drum("z", (23, 29, 0), 1.4, (36, 39.4), "copper", sides=10)], *go)
    rail = group([box(21, 3, 24, 25, 78, 29, "steel")], go[0])
    return rig((5, 5, 4), group(solids + skins), rail, arm, [dict(g, ops=[*g["ops"], *go]) for g in sparks((23, 29, 39), .9, .1, 6, count=4, life=.35, up=2)], lamp(40, 80, 52))


def prop_mill():
    """A two-blade propeller lies on a rotary table while a spindle carves its twist. 5 x 5 x 5."""
    c, t = (40, 0, 36), 9.0
    solids = [box(0, 0, 0, 80, 4, 80, "graphite"), drum("y", c, 16, (4, 20), "green", sides=20), drum("y", c, 20, (20, 24), "steel", sides=20), *[box(x, 4, 62, x + 12, 80, 76, "green") for x in (0, 68)],
              box(0, 66, 58, 80, 78, 76, "green_rivet"), box(4, 4, 4, 22, 30, 14, "gray"), box(6, 18, 3.4, 20, 28, 4, "screen", glow=True), box(12, 4, 60, 68, 40, 66, "vent")]
    blades = [drum("y", c, 5, (24, 32), "bright", sides=14), *[box(c[0] - 4 + f * 18 - 15, 26, 32, c[0] + 4 + f * 18 + 15, 29, 40, "bright", turn=("x", 14 * f, (0, 27.5, 36))) for f in (-1, 1)]]
    walk = slide((1, 0, 0), curve(t, [(0, 0), (t / 2, 40), (t, 0)], ease=True))
    head = [box(12, 42, 28, 28, 70, 58, "lamp_amber"), box(14, 36, 30, 26, 42, 42, "gray")]
    cutter = group([drum("y", (20, 0, 36), 2, (30, 36), "copper", sides=6)], spin("y", (20, 0, 36), .4), walk)
    chips = [dict(g, ops=[*g["ops"], walk]) for g in sparks((20, 30, 36), .5, .1, 8, count=6, life=.35, up=3)]
    return rig((5, 5, 5), group(solids), group(blades), group(head, walk), cutter, chips, lamp(40, 78, 68))


def gyro_bench():
    """A clean bench under a lit hood; a gyroscope spins up in its gimbals between two technician screens. 4 x 3 x 3."""
    c = (32, 27, 22)
    solids = [box(0, 0, 4, 64, 3, 48, "graphite"), box(2, 3, 8, 62, 15, 46, "white"), box(0, 15, 4, 64, 17, 48, "steel"), box(0, 17, 42, 64, 48, 48, "white"), box(0, 43, 14, 64, 48, 42, "white"), box(4, 42, 18, 60, 43, 38, "light", glow=True),
              box(0, 0, 0, 64, 1, 4, "hazard"), *[s for x in (4, 46) for s in (box(x, 20, 36, x + 14, 32, 38, "graphite"), box(x + 1, 21, 35.4, x + 13, 31, 36, "screen", glow=True), box(x + 5, 17, 36, x + 9, 20, 40, "graphite"))],
              box(6, 17, 10, 16, 19, 18, "copper"), box(48, 17, 10, 58, 18.4, 20, "green"), box(26, 17, 16, 38, 18.4, 28, "graphite")]
    ring = [drum("z", c, 8, (21, 23), "bright", hollow=6.6, sides=18), box(31.2, 18.4, 21, 32.8, 19.4, 23, "bright")]
    rotor = [drum("y", c, 5, (25.6, 28.4), "copper", "bright", sides=14), drum("y", c, .8, (20.6, 33.4), "steel", sides=8)]
    return rig((4, 3, 3), group(solids), group(ring), group(rotor, spin("y", c, .7), swing("z", c, curve(6, [(0, -8), (3, 8), (6, -8)], ease=True)), when=RUN), group(rotor, when=STILL), lamp(58, 48, 44))


def carbonizer():
    """White strands go into a long furnace and come out black onto a winder. 9 x 5 x 4."""
    solids = [box(0, 0, 0, 144, 4, 64, "graphite"), box(34, 4, 10, 110, 14, 56, "gray"), box(34, 14, 8, 110, 52, 58, "white"), *[box(x, 13, 7, x + 3, 54, 59, "steel_rivet") for x in (34, 58, 83, 107)],
              *[drum("y", (x, 0, 36), 5, (52, 72), "steel", "soot", sides=14) for x in (48, 96)], drum("x", (0, 72, 36), 5, (44, 100), "steel", sides=14), box(66, 68, 30, 78, 80, 42, "gray"),
              *[box(x, 4, z, x + 5, 44, z + 4, "lamp_amber") for x in (8, 128) for z in (10, 50)], *console(68, 26, 8.4), *[box(x, 28, 14, x + 1, 36, 52, "graphite") for x in (33, 110)]]
    heat = group([box(x, 20, 7.6, x + 14, 24, 8.2, "hot", glow=True) for x in (40, 88)], when=RUN)
    web = lambda a, b, tex: [box(a, 31.4, 16 + 3 * k, b, 32.2, 17.4 + 3 * k, tex) for k in range(12)]
    reels = []
    for x, tex in ((11, "white"), (131, "soot")):
        at = (x, 32, 32)
        roll = [drum("z", at, 9, (15, 51), tex, "steel", sides=16), *[drum("z", at, 12, s, "steel", sides=16) for s in ((13, 15), (51, 53))], box(x - 11, 31, 12.4, x + 11, 33, 13, "bright")]
        reels += [group(roll, spin("z", at, 4), when=RUN), group(roll, when=STILL)]
    return rig((9, 5, 4), group(solids + web(20, 34, "white") + web(110, 122, "soot")), heat, reels, puffs((72, 80, 36), 8, 3, 4, 2, "puff", (2, 0)), lamp(104, 54, 52))


def layup():
    """A fibre placement head runs along a turning mandrel, winding a black barrel. 9 x 7 x 7."""
    c, t = (0, 52, 66), 12.0
    solids = [box(0, 0, 0, 144, 4, 112, "graphite"), box(0, 4, 3, 144, 4.4, 6, "hazard"), *[box(x, 4, 44, x + 12, 72, 88, "white") for x in (0, 132)], *[drum("x", c, 12, s, "steel", sides=16) for s in ((12, 16), (128, 132))],
              *[box(0, 4, z, 144, 10, z + 6, "gray") for z in (10, 26)], *[box(0, 10, z + 2, 144, 11.4, z + 4, "bright") for z in (10, 26)], box(0, 4, 100, 144, 112, 106, "white"), box(0, 108, 84, 144, 112, 106, "white"),
              box(6, 106.6, 88, 138, 108, 94, "light", glow=True), box(54, 4, 90, 90, 40, 100, "gray"), box(60, 22, 89.4, 84, 36, 90, "screen", glow=True)]
    work = [drum("x", c, 30, (18, 126), "graphite", "steel", sides=24), drum("x", c, 31, (24, 120), "soot", sides=24), *[box(24, c[1] + 30.4, c[2] - 1, 120, c[1] + 31.6, c[2] + 1, "graphite", turn=("x", a, c)) for a in range(0, 360, 30)]]
    walk = slide((1, 0, 0), curve(t, [(0, 0), (t / 2, 84), (t, 0)], ease=True))
    cart = [box(20, 11.4, 8, 40, 20, 34, "lamp_amber"), box(24, 20, 12, 36, 66, 26, "lamp_amber"), box(24, 46, 26, 36, 58, 32, "white"), box(26, 48, 32, 34, 56, 35, "copper"), *[drum("x", (0, y, 18), 6, (18, 24), "soot", "bright", sides=14) for y in (44, 60)]]
    glow = group([box(27, 50.6, 34.4, 33, 53.4, 35.4, "hot", glow=True)], walk, when=RUN)
    return rig((9, 7, 7), group(solids), group(work, spin("x", c, 6), when=RUN), group(work, when=STILL), group(cart, walk), glow, lamp(136, 72, 60))


def autoclave():
    """A long pressure vessel; its round door draws out on the rails and shows the barrel inside. 12 x 7 x 7."""
    c, r = (0, 58, 60), 46
    w = 192
    solids = [box(0, 0, 0, w, 4, 112, "graphite"), *[box(x, 4, 24, x + 10, 24, 96, "lamp_amber") for x in (64, 112, 160)], drum("x", c, r, (48, 178), "white", hollow=r - 5, sides=28), drum("x", c, r - 1, (174, 180), "white", sides=28),
              drum("x", c, r - 10, (180, 188), "white", sides=24), drum("x", c, r - 24, (188, 192), "steel", sides=18), *[drum("x", c, r + 2.4, s, "steel_rivet", hollow=r - 5, sides=28) for s in ((46, 52), (96, 99), (140, 143))],
              *[drum("y", (x, 0, 60), 5, (102, 109), "steel", sides=14) for x in (80, 124, 160)], drum("x", (0, 109, 60), 3, (76, 166), "copper", sides=12), box(150, 4, 2, 184, 44, 14, "gray"), box(156, 24, 1.4, 178, 40, 2, "screen", glow=True),
              *[box(2, 4, z, 176, 7, z + 4, "steel") for z in (44, 72)], box(52, 17, 40, 172, 19, 80, "gray")]
    t = 20.0
    door = [drum("x", c, r, (40, 46), "white", sides=28), drum("x", c, r - 12, (36, 40), "white", sides=24), drum("x", c, 8, (33, 36), "steel", sides=14), box(34, 56, 40, 36, 60, 80, "steel")]
    door += [box(36, 7, z - 1, 46, 16, z + 5, "lamp_amber") for z in (44, 72)]
    draw = slide((-1, 0, 0), curve(t, [(0, 0), (12, 0), (14, 32), (18, 32), (t, 0)], ease=True))
    heat = group([drum("x", c, r - 6, (53, 54), "ember", hollow=r - 9, sides=24, glow=True)], shown((53, 58, 60), t, 0, 12.4), when=RUN)
    cargo = group(barrel("x", (0, 56, 60), 28, (62, 166), "soot", "graphite", 5) + [box(62, 19, 46, 166, 28, 74, "lamp_amber")])
    return rig((12, 7, 7), group(solids), group(door, draw, when=RUN), group(door, when=STILL), heat, cargo, puffs((124, 110, 60), 1.8, 3, 4, 2, "puff", (1, 0)), lamp(166, 44, 8))


RIGS = {"air_stretcher": stretcher, "air_riveter": riveter, "air_wing_jig": wing_jig, "air_tail_jig": tail_jig, "air_prop_mill": prop_mill, "air_gyro_bench": gyro_bench,
        "air_carbonizer": carbonizer, "air_layup": layup, "air_autoclave": autoclave}
BLOCKS = {f"{k}_t{5 if k in ('air_carbonizer', 'air_layup', 'air_autoclave') else 4}": k for k in RIGS}
CELLS = "shape"
