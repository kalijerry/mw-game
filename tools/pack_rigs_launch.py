"""The launch site: pad, service tower, crawler dock and control desk, and the things that move between them.
One block is a metre. The tower goes behind the pad (to its south), so its arms reach north to the rocket.
The rockets, the crawler and the fire are not blocks: the client stands them by name."""
import math

from pack_rig_kit import box, curve, drum, group, ladder, lamp, puffs, rig, slide, spin, swell, trim
from pack_rigs_chip import RUN
from pack_rocket_parts import booster, carrier, reusable, sounding

STILL = ["idle", "fault"]


def lattice(x0, z0, x1, z1, y0, y1, step=32, tex="red", leg=5):
    """Four legs tied by rings and stepped braces."""
    out = [box(x, y0, z, x + leg, y1, z + leg, tex) for x in (x0, x1 - leg) for z in (z0, z1 - leg)]
    y, flip = y0 + step, False
    while y <= y1:
        out += [box(x0, y - 3, z, x1, y, z + 3, tex) for z in (z0 + 1, z1 - 4)] + [box(x, y - 3, z0, x + 3, y, z1, tex) for x in (x0 + 1, x1 - 4)]
        n = 6
        for k in range(n):
            a, b = x0 + (x1 - x0) * k / n, x0 + (x1 - x0) * (k + 1) / n
            low = y - step + (step - 3) * ((n - 1 - k) if flip else k) / n
            out += [box(a, low, z, b, low + step / n + 2, z + 2, "white") for z in (z0 + 1.5, z1 - 3.5)]
        y, flip = y + step, not flip
    return out


def pad():
    """A flat apron with a flame trench, four hold-down posts and flood lights. 15 x 5 x 15."""
    w, m = 240, 120
    solids = [box(0, 0, 0, w, 2, w, "stone"), box(m - 22, 2, 0, m + 22, 2.4, w, "soot"), *[box(x, 2, 0, x + 3, 3.4, w, "hazard") for x in (m - 25, m + 22)],
              *[box(m - 22, 2.4, z, m + 22, 3, z + 2, "steel") for z in range(6, w, 12) if abs(z - m) > 44], drum("y", (m, 0, m), 40, (2, 2.8), "graphite", hollow=30, sides=24)]
    for sx in (-1, 1):
        for sz in (-1, 1):
            x, z = m + 62 * sx, m + 62 * sz
            solids += [box(x - 9, 2, z - 9, x + 9, 10, z + 9, "gray"), box(x - 6, 10, z - 6, x + 6, 72, z + 6, "white"), box(x - 7, 66, z - 7, x + 7, 74, z + 7, "lamp_amber")]
            # The clamp steps in from its post to the rocket's skirt.
            solids += [box(x - sx * 8 * k - 5, 66 + k, z - sz * 8 * k - 5, x - sx * 8 * k + 5, 71 + k, z - sz * 8 * k + 5, "steel") for k in range(1, 6)]
            a, b = m + 112 * sx, m + 112 * sz
            solids += [box(a - 2, 2, b - 2, a + 2, 72, b + 2, "steel"), box(a - 7, 72, b - 3, a + 7, 80, b + 3, "graphite"), box(a - 6, 73, b - 3 - .6 * (sz > 0), a + 6, 79, b + 3 + .6 * (sz < 0), "light", glow=True)]
    # Water pipes run along both sides of the trench and spray while the clock runs.
    solids += [drum("z", (m + 34 * s, 5, 0), 3, (10, 230), "cyan", sides=10) for s in (-1, 1)]
    spray = [p for s in (-1, 1) for z in (60, 100, 140, 180) for p in puffs((m + 34 * s, 8, z), 16, 3, 1.6, 3, "puff", (-14 * s, 0))]
    return rig((15, 5, 15), group(solids), *spray)


def tower():
    """A lattice tower 32 m tall. Its arms lie on the rocket while it is filled and are swung aside at other times. 8 x 32 x 8."""
    w, h = 128, 512
    solids = [box(0, 0, 0, w, 6, w, "stone"), *lattice(6, 10, w - 6, w - 6, 6, 480, 48), *[box(a, 480, b, c, 486, d, "gray") for a, b, c, d in ((4, 8, w - 4, 88), (4, 88, 94, 100), (112, 88, w - 4, 100), (4, 100, w - 4, w - 4))]]
    floors = range(54, 480, 48)
    for y in floors:
        solids += [box(8, y, 12, 56, y + 2, w - 8, "graphite"), box(56, y, 12, w - 8, y + 2, 84, "graphite")]
        solids += [box(8, y + h2, 11, w - 8, y + h2 + 1.4, 12.4, "lamp_amber") for h2 in (8, 16)]
    # Lift shaft at the back, a ladder beside it up through a hatch in the roof, pipes up the front corner.
    solids += [box(60, 6, 88, 92, 500, 118, "white"), *[box(68, y + 4, 87, 84, y + 28, 88, "vent_white") for y in floors], *ladder(96, 100, 6, 486)]
    solids += [drum("y", (x, 0, 16), 3, (6, 440), tex, sides=10) for x, tex in ((14, "cyan"), (22, "white"), (30, "copper"))]
    solids += [box(50, 486, 50, 78, 504, 78, "graphite"), box(62, 500, 62, 66, h, 66, "bright"), box(20, 486, 20, 24, 498, 24, "light", glow=True), box(104, 486, 20, 108, 498, 24, "light", glow=True)]
    arms = [(118, 10, "steel"), (262, 10, "steel"), (406, 14, "white")]
    out, aside = [], []
    for y, tall, tex in arms:
        out += [box(24, y, -88, 36, y + 3, 14, "graphite"), box(24, y + tall, -88, 26, y + tall + 2, 14, tex), box(34, y + tall, -88, 36, y + tall + 2, 14, tex), box(20, y - 4, -96, 40, y + tall + 4, -82, tex),
                drum("z", (30, y - 3, 0), 2.4, (-90, 14), "cyan", sides=8), *[box(24, y + 3, z, 36, y + tall, z + 1.4, tex) for z in range(-80, 10, 18)]]
        aside += [box(-88, y, 14, 14, y + 3, 26, "graphite"), box(-88, y + tall, 14, 14, y + tall + 2, 16, tex), box(-88, y + tall, 24, 14, y + tall + 2, 26, tex), box(-96, y - 4, 10, -82, y + tall + 4, 30, tex), drum("x", (0, y - 3, 20), 2.4, (-90, 14), "cyan", sides=8)]
    beacon = group([box(60, 504, 60, 68, 508, 68, "lamp_red", glow=True)], swell((64, 506, 64), curve(2, [(0, 1), (.9, 1), (1, .1), (1.9, .1), (2, 1)])), always=True)
    return rig((8, 32, 8), group(solids), group(trim(out), when=RUN), group(trim(aside), when=STILL), beacon)


def dock():
    """An open bay where the crawler waits, a work stair on each side. 13 x 10 x 17."""
    w, d = 208, 272
    solids = [box(0, 0, 0, w, 2, d, "stone"), *[box(x, 2, 8, x + 3, 3, d - 8, "hazard") for x in (34, w - 37)], *[box(x, 2, 0, x + 26, 2.6, d, "graphite") for x in (46, w - 72)]]
    for x0 in (2, w - 32):
        solids += lattice(x0, 30, x0 + 30, d - 30, 2, 130, 32, "lamp_amber", 4)
        inner = x0 + 30 if x0 < 50 else x0
        for y in (34, 66, 98, 130):
            solids += [box(x0, y, 30, x0 + 30, y + 2, d - 30, "graphite"), *[box(inner - .7, y + k, 30, inner + .7, y + k + 1.4, d - 30, "white") for k in (8, 16)]]
        solids += [box(x0 + 8, 132, 110, x0 + 22, 150, 160, "white"), box(x0 + 7, 136, 112, x0 + 23, 144, 158, "vent_white"), *ladder(x0 + 8, 28.6, 2, 132)]
        solids += [box(x0 + 13, 132, z, x0 + 17, 160, z + 4, "steel") for z in (40, d - 44)] + [box(x0 + 8, 152, z - 4, x0 + 22, 160, z + 8, "light", glow=True) for z in (40, d - 44)]
    solids += [box(4, 2, 6, 24, 20, 14, "white"), box(5, 12, 5.4, 23, 19, 6, "screen", glow=True)]
    turn = [group([drum("y", (x, 0, 135), 6, (150, 154), "graphite", "steel", sides=6)], spin("y", (x, 0, 135), 3), when=RUN) for x in (17, w - 17)]
    return rig((13, 10, 17), group(solids), *turn, lamp(14, 20, 10))


def desk():
    """The control room's front row: three seats of screens under a wall with the flight path on it. 5 x 3 x 2."""
    solids = [box(0, 0, 0, 80, 2, 32, "graphite"), box(2, 2, 26, 78, 48, 31, "white"), box(4, 16, 25.4, 76, 46, 26, "graphite"), box(6, 18, 24.9, 74, 44, 25.5, "screen", glow=True), box(2, 2, 6, 78, 11, 17, "white"), box(0, 11, 4, 80, 12.6, 18, "gray")]
    for x in (5, 30, 55):
        solids += [box(x, 12.6, 13, x + 20, 23, 15, "graphite"), box(x + 1, 13.6, 12.5, x + 19, 22, 13.1, "screen", glow=True), box(x + 4, 12.6, 6, x + 16, 13.2, 10.6, "gray", up="board")]
    # The climb drawn on the wall, step by step.
    path = [box(10 + 5 * n, 20 + 22 * (n / 11) ** .6, 24.4, 13 + 5 * n, 21.4 + 22 * (n / 11) ** .6, 25, "lamp_amber", glow=True) for n in range(12)]
    dot = group([box(8.6, 19, 24, 11.4, 21.8, 25, "light", glow=True)], slide((1, 0, 0), curve(8, [(0, 0), (8, 55)])), slide((0, 1, 0), curve(8, [(8 * n / 11, 22 * (n / 11) ** .6) for n in range(12)])), when=RUN)
    big = box(36, 12.6, 5, 41, 14.6, 9, "lamp_red", glow=True)
    return rig((5, 3, 2), group([*solids, big]), group(path), dot, lamp(76, 12.6, 14))


def crawler():
    """Carries a rocket upright, 4 m from the ground to its deck. It drives east. 8 x 4 x 6."""
    solids = [box(4, 30, 6, 124, 46, 90, "gray"), box(0, 46, 2, 128, 52, 94, "lamp_amber"), box(2, 52, 4, 126, 54, 92, "graphite"), drum("y", (64, 0, 48), 27, (54, 64), "steel_rivet", hollow=20, sides=20), drum("y", (64, 0, 48), 20, (54, 57), "soot", sides=16)]
    solids += [box(112, 54, 34, 126, 62, 62, "white"), box(126, 55.5, 36, 126.6, 61, 60, "screen"), *[box(8 + 30 * k, 33, 5.2, 28 + 30 * k, 43, 6, "vent_white") for k in range(4)]]
    for x in (0, 80):
        for z in (0, 70):
            solids += [box(x + 6, 4, z, x + 42, 26, z + 26, "graphite"), *[drum("z", (c, 13, 0), 13, (z, z + 26), "graphite", sides=14) for c in (x + 12, x + 36)], *[drum("z", (c, 13, 0), 8, (z - .6, z + 26.6), "steel", sides=12) for c in (x + 12, x + 24, x + 36)],
                       *[box(x + 4 + 6 * k, 0, z - .5, x + 7 + 6 * k, 2, z + 26.5, "steel") for k in range(7)], drum("y", (x + 24, 0, z + 13), 8, (24, 32), "bright", sides=12)]
    return rig((8, 4, 6), group(solids))


def upright(make, wide, tall):
    """A rocket on its own, standing in the middle of its cell."""
    return lambda: rig((wide, tall, wide), group(make("y", 0, (8 * wide, 0, 8 * wide))))


def flame():
    """The fire under the bells: a white core in an orange sleeve that never holds still. Its top is the rocket's foot. 4 x 14 x 4."""
    c, top = 32, 224
    out = []
    for n, (r, long, tex) in enumerate(((20, 60, "light"), (24, 110, "hot"), (18, 170, "fire"), (12, 215, "ember"))):
        slices = 6
        solid = [drum("y", (c, 0, c), r * (1 - .75 * (k / slices) ** 1.5), (top - long * (k + 1) / slices, top - long * k / slices), tex, sides=12, glow=True) for k in range(slices)]
        t = .23 + .07 * n
        out.append(group(solid, swell((c, top, c), curve(t, [(0, 1), (t / 2, .86), (t, 1)], phase=.05 * n)), always=True))
    return rig((4, 14, 4), *out)


def cloud():
    """Steam and dust that roll out over the apron at lift-off and landing, two rings deep. 15 x 6 x 15."""
    m = 120
    out = []
    for ring, (count, start, far, rise, size) in enumerate(((20, 30, 280, 36, 19), (13, 16, 150, 84, 25))):
        for n in range(count):
            a = math.tau * (n + .5 * ring) / count
            dx, dz = math.cos(a), math.sin(a)
            out += puffs((m + start * dx, 12 + 5 * (3 * n % 5), m + start * dz), rise, 3, 4 + ring, size, "puff", (far * dx, far * dz), always=True)
    return rig((15, 6, 15), *out)


def trail():
    """One length of the smoke column a climbing rocket leaves behind; the client stacks these. 5 x 8 x 5."""
    c = 40
    out = []
    for n in range(5):
        a = 2.4 * n
        dx, dz = math.cos(a), math.sin(a)
        out += puffs((c + 9 * dx, 14 + 24 * n, c + 9 * dz), 10, 2, 3.2 + .3 * n, 19, "puff", (16 * dx, 16 * dz), always=True)
    return rig((5, 8, 5), *out)


def vapour():
    """Cold vapour that falls from the tanks while they are full. 6 x 20 x 6."""
    c = 48
    out = [p for s, y in ((-1, 120), (1, 210), (-1, 300)) for p in puffs((c + 26 * s, y, c), -40, 4, 3, 5, "puff", (22 * s, 8), always=True)]
    return rig((6, 20, 6), *out)


MACHINES = {"launch_pad": pad, "launch_tower": tower, "crawler_dock": dock, "launch_desk": desk}
RIGS = {**MACHINES, "rocket_crawler": crawler, "rocket_sounding": upright(sounding, 3, 13), "rocket_carrier": upright(carrier, 4, 28), "rocket_reusable": upright(reusable, 5, 28),
        "rocket_booster_down": lambda: rig((9, 17, 9), group(booster("y", 2, (72, 0, 72), used=True, legs=True))), "rocket_flame": flame, "rocket_cloud": cloud, "rocket_trail": trail, "rocket_vapour": vapour}
LOOSE = tuple(name for name in RIGS if name not in MACHINES)
BLOCKS = {f"{k}_t6": k for k in MACHINES}
CELLS = "shape"
