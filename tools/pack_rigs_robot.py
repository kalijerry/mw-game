"""Stations of the robot plant, one block to the metre: coil winder, reducer bench, joint line, sensor bench, the two final
assembly cells, hover cage, driving course, coil printer and direct-drive joint cell. White shells and orange arms; the arms are
the ones from the car plant. Switchgear, desks and hoists are the shared cabinets."""

from pack_rig_kit import box, curve, drum, gear, group, lamp, rig, shown, slide, spin, swing
from pack_rigs_car import robot, track
from pack_rigs_chip import RUN, cabinet, console

STILL = ["idle", "fault"]


def grip(a, h, s):
    """Two fingers under a wrist."""
    return [box(a - 3, h - 5, s - 1.6, a + 3, h - 2, s + 1.6, "graphite"), *[box(a + d, h - 10, s - 1, a + d + 1, h - 5, s + 1, "bright") for d in (-3, 2)]]


def driver(a, h, s):
    """A screwdriver under a wrist."""
    return [drum("y", (a, 0, s), 1.8, (h - 8, h - 2), "graphite", sides=10), drum("y", (a, 0, s), .7, (h - 13, h - 8), "bright", sides=8)]


def joint(x, y, z, tex="white"):
    """One joint module lying on its side."""
    return [drum("x", (0, y, z), 3.4, (x - 4, x + 4), tex, "graphite", sides=14), drum("x", (0, y, z), 3.7, (x - .8, x + .8), "lamp_amber", sides=14)]


def rotor(x, y, z):
    """Hub and two blades, ready to spin about its own middle."""
    return [drum("y", (x, 0, z), 1, (y, y + 1.6), "graphite", sides=8), box(x - 8, y + .6, z - .9, x + 8, y + 1.1, z + .9, "graphite"), box(x - .9, y + .6, z - 8, x + .9, y + 1.1, z + 8, "graphite")]


ROTORS = [(a, b) for a in (-15, 15) for b in (-13, 13)]


def carrier(x, y, z, arms=True, head=True):
    """The carrying robot on its skids at `y`, nose north, rotors left out."""
    out = [box(x - 7, y + 7, z - 10, x + 7, y + 14, z + 10, "white"), box(x - 5, y + 14, z - 8, x + 5, y + 15.4, z + 8, "graphite"), box(x - 7.3, y + 9, z - 6, x + 7.3, y + 10.4, z + 8, "lamp_amber"),
           *[box(a, y, z - 10, a + 1.4, y + 1.4, z + 10, "graphite") for a in (x - 7, x + 5.6)], *[box(a, y + 1.4, b, a + 1.4, y + 7, b + 1.4, "gray") for a in (x - 7, x + 5.6) for b in (z - 7, z + 5.6)]]
    if arms:
        out += [s for a, b in ROTORS for s in (box(min(x, x + a), y + 11, z + b - 1.2, max(x, x + a), y + 13, z + b + 1.2, "gray"), drum("y", (x + a, 0, z + b), 2.4, (y + 10, y + 14.6), "white", "graphite", sides=12))]
    if head:
        out += [box(x - 4, y + 6, z - 14, x + 4, y + 12, z - 10, "graphite"), box(x - 3, y + 8, z - 14.4, x + 3, y + 10, z - 14, "cyan", glow=True)]
    return out


def builder(x, y, z, arms=True, head=True):
    """The building robot on its tracks at `y`, facing north."""
    out = [s for a in (x - 13, x + 7) for s in (box(a, y + 1.4, z - 12, a + 6, y + 8, z + 12, "graphite"), *[drum("x", (0, y + 4.2, b), 4.2, (a - .3, a + 6.3), "graphite", "gray", sides=14) for b in (z - 12, z + 12)],
                                             *[drum("x", (0, y + 3.6, b), 2.4, (a - .5, a + 6.5), "steel", sides=10) for b in (z - 4, z + 4)])]
    out += [box(x - 8, y + 5, z - 11, x + 8, y + 12, z + 12, "lamp_amber"), drum("y", (x, 0, z), 6, (y + 12, y + 15), "graphite", sides=16), box(x - 8, y + 15, z - 6, x + 8, y + 29, z + 7, "white"),
            box(x - 5, y + 17, z + 7, x + 5, y + 27, z + 10, "gray"), box(x - 6, y + 22, z - 6.4, x + 6, y + 24, z - 6, "lamp_amber")]
    if arms:
        out += [s for f in (-1, 1) for s in (drum("x", (0, y + 26, z), 3.4, (min(x + 8 * f, x + 12 * f), max(x + 8 * f, x + 12 * f)), "graphite", sides=12), box(x + 12 * f - 2, y + 13, z - 2, x + 12 * f + 2, y + 27, z + 2, "lamp_amber"),
                                             box(x + 12 * f - 1.6, y + 11.4, z - 14, x + 12 * f + 1.6, y + 14.6, z + 1.6, "white"), box(x + 12 * f - 2.4, y + 10.6, z - 18, x + 12 * f + 2.4, y + 15.4, z - 14, "graphite"))]
    if head:
        out += [drum("y", (x, 0, z), 2, (y + 29, y + 31), "graphite", sides=10), box(x - 5, y + 31, z - 5, x + 5, y + 37, z + 4, "white"), box(x - 4, y + 33, z - 5.4, x + 4, y + 35.4, z - 5, "cyan", glow=True)]
    return out


def winder():
    """Three spindles draw copper off big reels and lay it on motor stators. 5 x 4 x 4."""
    solids = [*cabinet(0, 0, 12, 80, 22, 64), box(0, 22, 44, 80, 60, 64, "white"), box(1, 60, 45, 79, 62, 63, "graphite"), box(0, 54, 43.4, 80, 55.4, 44, "lamp_amber", glow=True), *console(62, 34, 43), box(4, 26, 63.6, 36, 52, 64, "vent_white"),
              box(0, 58, 14, 80, 62, 18, "gray"), *[box(x, 22, 14, x + 3, 58, 18, "white") for x in (0, 77)], box(2, 3, 2, 78, 16, 12, "gray", up="steel")]
    moving, t = [], 4
    for k, x in enumerate((13, 33, 53)):
        reel = [drum("z", (x, 40, 0), 7, (36, 42), "copper", "coil", sides=16), drum("z", (x, 40, 0), 8, (35, 36), "bright", sides=16), drum("z", (x, 40, 0), 8, (42, 43), "bright", sides=16)]
        stator = [drum("z", (x, 27, 0), 5, (22, 30), "steel", "copper", hollow=2, sides=16), *gear("z", (x, 27, 0), 4.6, (23, 29), "copper", 8, 1.4)]
        moving += [group(reel, spin("z", (x, 40, 39), 5)), group(stator, spin("z", (x, 27, 26), 1.2, .2 * k), when=RUN), group(stator, when=STILL),
                   group([box(x - .3, 31, 25.6, x + .3, 58, 26.2, "copper")]), group([box(x - 2, 33, 24, x + 2, 38, 28, "graphite")], slide((0, 0, 1), curve(t, [(0, -3), (2, 3), (t, -3)], ease=True, phase=.5 * k)))]
    return rig((5, 4, 4), group(solids), moving, lamp(74, 60, 52))


def reducer_bench():
    """A press seats ring gears while a finished set turns on the check stand. 5 x 4 x 4."""
    solids = [*cabinet(0, 0, 8, 80, 20, 64), box(0, 20, 46, 80, 58, 64, "white"), box(1, 58, 47, 79, 60, 63, "graphite"), box(0, 52, 45.4, 80, 53.4, 46, "cyan", glow=True), *console(64, 32, 45),
              *[box(x, 20, 20, x + 4, 60, 40, "steel") for x in (4, 28)], box(3, 54, 18, 33, 63, 42, "white"), drum("y", (18, 0, 30), 5, (48, 54), "bright", sides=14), drum("y", (18, 0, 30), 8, (20, 23), "steel", sides=18), drum("y", (50, 0, 30), 9, (20, 22), "graphite", sides=18),
              *[drum("y", (39 + 5 * k, 0, 13), 2.2, (20, 21 + k), "bright", "graphite", sides=12) for k in range(4)], box(8, 24, 63.6, 60, 50, 64, "vent_white")]
    ram = group([drum("y", (18, 0, 30), 4, (36, 48), "bright", sides=14), drum("y", (18, 0, 30), 6, (33, 36), "steel", sides=16)], slide((0, 1, 0), curve(4, [(0, 0), (1, 0), (1.8, -5), (2.6, -5), (3.2, 0), (4, 0)], ease=True)))
    ring = group([drum("y", (18, 0, 30), 6, (23, 27), "steel_rivet", "bright", hollow=3.4, sides=18)])
    sun, planets = gear("y", (50, 0, 30), 2.6, (22, 27), "brass", 8), [(50, 24.4), (45.2, 32.8), (54.8, 32.8)]
    turning = [group(sun, spin("y", (50, 0, 30), 1), when=RUN), *[group(gear("y", (a, 0, b), 2, (22, 26), "bright", 8), spin("y", (a, 0, b), -1.4), spin("y", (50, 0, 30), 6), when=RUN) for a, b in planets]]
    still = group([*sun, *[s for a, b in planets for s in gear("y", (a, 0, b), 2, (22, 26), "bright", 8)]], when=STILL)
    return rig((5, 4, 4), group(solids), ram, ring, turning, still, group([drum("y", (50, 0, 30), 9, (22, 25), "gray", hollow=7.4, sides=18)]), lamp(74, 58, 54))


def joint_line():
    """Joints ride a belt past three arms: motor in, reducer on, board and cover, then a spin test. 10 x 5 x 5."""
    t = 8.0
    solids = [box(0, 0, 0, 160, 3, 80, "graphite"), *track(0, 160, 18, 24), box(0, 3, 62, 160, 26, 80, "white"), box(0, 26, 72, 160, 66, 80, "white"), box(0, 66, 40, 160, 72, 80, "white"), box(0, 72, 42, 160, 74, 78, "graphite"),
              box(0, 67, 39.4, 160, 68.6, 40, "lamp_amber", glow=True), box(6, 64.6, 44, 154, 66, 48, "light", glow=True), *[box(x, 3, 40, x + 3, 66, 44, "white") for x in (0, 157)], *console(4, 38, 71.6), *[box(x, 30, 71.4, x + 22, 58, 72.2, "vent_white") for x in (26, 78, 130)],
              *[box(x - 9, 26, 63, x + 9, 34, 71, tex, up="graphite") for x, tex in ((54, "copper"), (106, "bright"))], box(138, 18, 14, 154, 20, 34, "gray"), box(151, 20, 16, 154, 32, 32, "graphite")]
    moving = [group([box(x - 5, 18, 19, x + 5, 20, 29, "graphite"), *joint(x, 23, 24)], slide((1, 0, 0), curve(t / 2, [(0, 0), (2.4, 0), (3.9, 30), (t / 2, 30)], ease=True)), when=RUN) for x in (12, 42, 72, 102)]
    moving.append(group([s for x in (12, 42, 72, 102) for s in (box(x - 5, 18, 19, x + 5, 20, 29, "graphite"), *joint(x, 23, 24))], when=STILL))
    for k, (x, tool) in enumerate(((30, grip), (80, driver), (128, grip))):
        poses = [(0, 22, 20), (1, 26, 12), (1.8, 26, 12), (2.8, 20, 26), (t / 2, 22, 20)]
        moving += robot(x, 54, -1, poses, t / 2, tool, foot=16)
    moving.append(group(joint(146, 24, 24, "bright"), spin("x", (146, 24, 24), 1), when=RUN))
    return rig((10, 5, 5), group(solids), moving, lamp(150, 72, 60))


def head_bench():
    """Lenses go into sensor heads on a turntable; each one then looks at a target. 4 x 4 x 4."""
    solids = [*cabinet(0, 0, 8, 64, 20, 64), box(0, 20, 48, 64, 58, 64, "white"), box(1, 58, 49, 63, 60, 63, "graphite"), box(0, 52, 47.4, 64, 53.4, 48, "cyan", glow=True), *console(48, 32, 47), drum("y", (26, 0, 28), 16, (20, 22), "graphite", sides=24),
              box(24, 50, 24, 28, 58, 48, "white"), box(22, 40, 24, 30, 52, 32, "graphite"), drum("y", (26, 0, 28), 2.4, (36, 40), "bright", "cyan", sides=12), box(50, 20, 12, 61, 38, 14, "white"), *[box(51 + 3.4 * (n % 3), 22 + 5 * (n // 3), 11.6, 53.6 + 3.4 * (n % 3), 26 + 5 * (n // 3), 12, "graphite") for n in range(0, 9, 2)]]
    heads = [s for a, b in ((26, 17), (37, 28), (26, 39), (15, 28)) for s in (box(a - 3.4, 22, b - 3, a + 3.4, 27, b + 3, "white"), box(a - 2.6, 23.6, b - 3.3, a + 2.6, 25.6, b - 3, "cyan", glow=True))]
    table = group(heads, swing("y", (26, 0, 28), curve(8, [(0, 0), (1.4, 0), (2, 90), (3.4, 90), (4, 180), (5.4, 180), (6, 270), (7.4, 270), (8, 360)], ease=True)))
    beam = group([box(25.6, 27, 16.6, 26.4, 36, 17.4, "light", glow=True)], when=RUN)
    return rig((4, 4, 4), group(solids), table, beam, lamp(58, 58, 54))


def carrier_line():
    """Two arms bolt rotor booms and a head on a flying robot held up in the light. 8 x 6 x 8."""
    x, z, y, t = 64, 62, 20, 16.0
    solids = [box(0, 0, 0, 128, 3, 128, "graphite"), box(0, 3, 0, 128, 3.6, 3, "hazard"), *[box(a, 3, b, a + 5, 86, b + 5, "white") for a in (0, 123) for b in (4, 119)], *[box(0, 86, b, 128, 93, b + 7, "white") for b in (3, 118)], *[box(a, 86, 10, a + 6, 93, 118, "white") for a in (0, 122)],
              *[box(14, 84, b, 114, 86, b + 6, "light", glow=True) for b in (40, 80)], *[box(6, 87, b, 122, 90, b + 4, "gray") for b in (41, 81)], box(0, 88, 2.4, 128, 89.6, 3, "lamp_amber", glow=True),
              box(40, 3, 40, 88, 14, 84, "gray"), box(38, 14, 38, 90, 16, 86, "steel_rivet"), box(4, 3, 102, 124, 24, 118, "white", up="graphite"), *[box(10 + 28 * n, 24, 104, 30 + 28 * n, 32, 116, tex) for n, tex in enumerate(("bright", "gray", "graphite", "lamp_amber"))], *console(8, 34, 10), box(8, 3, 10, 19, 32, 14, "white")]
    show = lambda a, b: shown((x, y + 8, z), t, a, b)
    work = [group([box(x - 9, 16, z - 9, x + 9, y, z + 9, "graphite")]), group(carrier(x, y, z, False, False), show(.6, 15.4)), group(carrier(x, y, z, True, False)[8:], show(5, 15.4)), group(carrier(x, y, z, False, True)[-2:], show(9.5, 15.4)),
            group([s for a, b in ROTORS for s in rotor(x + a, y + 14.6, z + b)], show(12, 15.4))]
    for f, base, tool in ((1, 22, grip), (-1, 100, driver)):
        poses = [(0, 20, 34), (2, 30, 18), (4, 32, 12), (5.5, 28, 20), (7, 20, 34), (9, 32, 14), (11, 26, 24), (12.5, 32, 12), (14, 22, 34), (t, 20, 34)]
        work += robot(x + 12 * f, base, f, poses, t, tool)
    return rig((8, 6, 8), group(solids), work, lamp(121, 93, 7))


def builder_line():
    """A tracked robot grows on a slow plate: chassis, torso, two arms and a head, four orange arms at work. 11 x 7 x 8."""
    x, z, y, t = 88, 62, 14, 16.0
    solids = [box(0, 0, 0, 176, 3, 128, "graphite"), box(0, 3, 0, 176, 3.6, 3, "hazard"), *[box(a, 3, b, a + 6, 100, b + 6, "white") for a in (0, 85, 170) for b in (120,)], *[box(a, 3, 3, a + 6, 100, 9, "white") for a in (0, 170)], *[box(0, 100, b, 176, 108, b + 8, "white") for b in (2, 119)], *[box(a, 100, 10, a + 8, 108, 119, "white") for a in (0, 84, 168)],
              *[box(12, 98, b, 164, 100, b + 6, "light", glow=True) for b in (36, 82)], *[box(8, 101, b, 168, 105, b + 4, "gray") for b in (37, 83)], box(0, 103, 1.4, 176, 104.6, 2, "lamp_amber", glow=True), box(56, 3, 34, 120, 11, 90, "gray"), box(54, 11, 32, 122, 14, 92, "steel_rivet"),
              *[box(a, 3, 104, a + 50, 22, 119, "white", up="graphite") for a in (10, 116)], *[box(a, 22, 106, a + 14, 32, 117, tex) for a, tex in ((12, "lamp_amber"), (30, "white"), (46, "graphite"), (120, "bright"), (140, "lamp_amber"))], *console(12, 34, 12), box(12, 3, 12, 23, 32, 16, "white"),
              # overhead hoist that brings the torso
              box(86, 92, 40, 90, 100, 84, "lamp_amber")]
    show = lambda a, b: shown((x, y + 16, z), t, a, b)
    whole = builder(x, y, z, True, True)
    base, torso, arms, head = whole[:11], whole[11:15], whole[15:23], whole[23:]
    drop = slide((0, 1, 0), curve(t, [(0, 34), (2.6, 34), (4.4, 0), (t, 0)], ease=True))
    work = [group(base, show(.5, 15.5)), group(torso, show(2.6, 15.5), drop), group(arms, show(7, 15.5)), group(head, show(11, 15.5)), group([box(x - .4, y + 30, z - .4, x + .4, 92, z + .4, "graphite")], show(0, 5))]
    for k, (a, b, f, tool) in enumerate(((62, 20, 1, grip), (114, 20, 1, driver), (62, 102, -1, driver), (114, 102, -1, grip))):
        poses = [(0, 18, 36), (3 + .4 * k, 20, 34), (5 + .3 * k, 34, 16), (7, 34, 12), (8.5, 24, 30), (10.5, 34, 22), (12.4 - .3 * k, 30, 26), (14, 20, 36), (t, 18, 36)]
        work += robot(a, b, f, poses, t, tool)
    return rig((11, 7, 8), group(solids), work, lamp(170, 108, 6))


def carrier_cage():
    """A netted cage where a finished flying robot lifts off, tilts and settles again. 8 x 8 x 8."""
    x, z, y, t = 64, 64, 9, 16.0
    solids = [box(0, 0, 0, 128, 3, 128, "graphite"), drum("y", (x, 0, z), 34, (3, 5), "white", sides=28), drum("y", (x, 0, z), 30, (5, 5.6), "graphite", sides=28), box(56, 5.6, 48, 60, 6, 80, "lamp_amber"), box(68, 5.6, 48, 72, 6, 80, "lamp_amber"), box(60, 5.6, 62, 68, 6, 66, "lamp_amber"),
              *[box(a, 3, b, a + 4, 122, b + 4, "white") for a in (0, 124) for b in (0, 124)], *[box(0, h, b, 128, h + (5 if h > 100 else 2), b + 4, "white") for h in (28, 66, 121) for b in (0, 124)], *[box(a, h, 4, a + 4, h + (5 if h > 100 else 2), 124, "white") for h in (28, 66, 121) for a in (0, 124)],
              # the net: thin verticals, close enough to read as mesh
              *[box(8 + 8 * n, 3, b, 8.7 + 8 * n, 121, b + .7, "gray") for n in range(15) for b in (1.6, 125.6)], *[box(a, 3, 8 + 8 * n, a + .7, 121, 8.7 + 8 * n, "gray") for n in range(15) for a in (1.6, 125.6)],
              *[box(1, 122, 8 + 16 * n, 127, 123, 9 + 16 * n, "gray") for n in range(7)], *[box(a, 100, b, a + 7, 107, b + 7, "graphite") for a in (5, 116) for b in (5, 116)], box(0, 118, 0, 128, 119.6, .6, "cyan", glow=True), box(6, 3, 4.4, 30, 26, 14, "white"), *console(12, 30, 6)]
    fly = slide((0, 1, 0), curve(t, [(0, 0), (2, 0), (5, 52), (7, 48), (9, 56), (11, 50), (14.4, 0), (t, 0)], ease=True))
    drift = slide((1, 0, 0), curve(t, [(0, 0), (4, 0), (6, -20), (9, 20), (11.4, 0), (t, 0)], ease=True))
    tilt = swing("z", (x, y + 10, z), curve(t, [(0, 0), (4, 0), (5, 10), (6, 0), (7.4, -12), (9, 0), (10.4, 9), (11.4, 0), (t, 0)], ease=True))
    air = [group(carrier(x, y - 3.4, z), tilt, drift, fly, when=RUN), *[group(rotor(x + a, y + 11.2, z + b), spin("y", (x + a, 0, z + b), .5 if a * b > 0 else -.5), tilt, drift, fly, when=RUN) for a, b in ROTORS]]
    rest = group([*carrier(x, y - 3.4, z), *[s for a, b in ROTORS for s in rotor(x + a, y + 11.2, z + b)]], when=STILL)
    return rig((8, 8, 8), group(solids), air, rest, lamp(120, 125, 6))


def builder_course():
    """A finished tracked robot drives over ramps and lifts a block at the end, watched from a rail. 12 x 5 x 6."""
    t, z = 24.0, 44
    solids = [box(0, 0, 0, 192, 3, 96, "graphite"), box(0, 3, 0, 192, 10, 3, "white"), box(0, 10, 1, 192, 11, 2, "cyan", glow=True), box(0, 3, 86, 192, 58, 96, "white"), box(0, 58, 84, 192, 62, 96, "graphite"), box(0, 54, 85.4, 192, 55.6, 86, "lamp_amber", glow=True), *[box(8 + 46 * n, 16, 85.4, 40 + 46 * n, 48, 86.2, "vent_white" if n % 2 else "screen", glow=n % 2 == 0) for n in range(4)],
              box(0, 3, 22, 192, 4, 66, "stone"), *[box(20 + 40 * n, 4, 24, 26 + 40 * n, 4.6, 64, "hazard") for n in range(4)], box(0, 66, 20, 192, 72, 26, "white"), *[box(a, 3, 21, a + 4, 66, 25, "white") for a in (0, 94, 188)], *[box(a, 66, 26, a + 4, 70, 96, "gray") for a in (0, 94, 188)], box(168, 4, 34, 180, 6, 54, "gray")]
    ride = slide((1, 0, 0), curve(t, [(0, 0), (1, 0), (8, 118), (13, 118), (20, 0), (t, 0)], ease=True))
    hop = slide((0, 1, 0), curve(t, [(0, 0), (2, 0), (2.4, .8), (2.9, 0), (5, 0), (5.4, .8), (5.9, 0), (15, 0), (15.4, .8), (15.9, 0), (18, 0), (18.4, .8), (18.9, 0), (t, 0)]))
    face = swing("y", (24, 0, z), curve(1, [(0, -90), (1, -90)]))
    moving = [group(builder(24, 4, z), face, ride, hop)]
    load = group([box(168, 6, 38, 180, 16, 50, "lamp_amber")], slide((0, 1, 0), curve(t, [(0, 0), (9, 0), (10.4, 9), (11.6, 9), (12.8, 0), (t, 0)], ease=True)))
    camera = group([box(20, 58, 19, 30, 66, 27, "graphite"), drum("y", (25, 0, 23), 2.6, (55, 58), "bright", "cyan", sides=12)], ride)
    return rig((12, 5, 6), group(solids), moving, load, camera, lamp(184, 72, 23))


def coil_printer():
    """Copper foil runs under a print bridge and comes out as flat coils, no wire and no winding. 9 x 4 x 5."""
    solids = [*cabinet(0, 0, 8, 144, 18, 74), box(0, 18, 66, 144, 58, 74, "white"), box(0, 58, 20, 144, 63, 74, "white"), box(0, 60, 19.4, 144, 61.4, 20, "violet", glow=True), *[box(a, 18, 20, a + 4, 58, 26, "white") for a in (0, 42, 98, 140)], *[box(6 + 47 * n, 22, 65.4, 40 + 47 * n, 50, 66.2, "vent_white") for n in range(3)],
              box(46, 34, 22, 98, 58, 66, "white"), box(46, 34, 21.4, 98, 36, 22, "violet", glow=True), *console(64, 44, 21.6), box(12, 20, 22, 132, 21, 62, "graphite"), *[box(a, 18, 12, a + 14, 24, 18, "gray") for a in (8, 120)]]
    reels = [group([drum("z", (a, 36, 0), 11, (28, 60), "copper", "coil", sides=20), drum("z", (a, 36, 0), 3, (24, 64), "steel", sides=12)], spin("z", (a, 36, 44), 5), when=RUN) for a in (18, 126)]
    still = group([s for a in (18, 126) for s in (drum("z", (a, 36, 0), 11, (28, 60), "copper", "coil", sides=20), drum("z", (a, 36, 0), 3, (24, 64), "steel", sides=12))], when=STILL)
    web = group([box(18, 24.4, 30, 126, 25, 58, "copper")])
    coils = [group([drum("y", (30 + 14 * n, 0, b), 4.6, (25, 25.5), "coil", sides=14)], slide((1, 0, 0), curve(2, [(0, 0), (2, 14)])), when=RUN) for n in range(6) for b in (37, 51)]
    beam = group([box(60, 26, 43.4, 84, 34, 44.6, "violet", glow=True)], slide((0, 0, 1), curve(1.5, [(0, -11), (.75, 11), (1.5, -11)])), when=RUN)
    return rig((9, 4, 5), group(solids), reels, still, web, coils, beam, lamp(136, 61, 40))


def direct_joint():
    """One arm stacks flat coils and magnets into a joint with no gears, then the joint swings a weight. 6 x 5 x 5."""
    t = 4.0
    solids = [box(0, 0, 0, 96, 3, 80, "graphite"), *cabinet(0, 3, 6, 96, 20, 36), box(0, 3, 66, 96, 70, 80, "white"), box(0, 70, 40, 96, 76, 80, "white"), box(1, 76, 41, 95, 78, 79, "graphite"), box(0, 72, 39.4, 96, 73.4, 40, "violet", glow=True), box(8, 68.4, 44, 88, 70, 48, "light", glow=True), *[box(a, 3, 40, a + 3, 70, 44, "white") for a in (0, 93)],
              *console(6, 38, 65.6), box(52, 26, 65.4, 88, 58, 66.2, "vent_white"), drum("y", (30, 0, 20), 8, (20, 22), "steel", sides=18), *[drum("y", (12, 0, 13 + 12 * n), 5, (20, 24 + 3 * n), tex, sides=14) for n, tex in ((0, "coil"), (1, "bright"))], box(64, 20, 24, 84, 44, 30, "white"), *[drum("y", (50 + 6 * n, 0, 11), 2.6, (20, 25), "white", "graphite", sides=12) for n in range(3)]]
    stack = [group([drum("y", (30, 0, 20), 5.4, (22 + 2 * n, 24 + 2 * n), tex, sides=16)], shown((30, 24, 20), t, .4 + .9 * n, 3.7)) for n, tex in enumerate(("white", "coil", "bright"))]
    arm = robot(30, 52, -1, [(0, 26, 22), (.9, 32, 12), (1.6, 26, 20), (2.2, 32, 14), (3, 24, 26), (t, 26, 22)], t, grip, foot=16)
    test = group([drum("z", (74, 36, 0), 5, (18, 24), "white", "lamp_amber", sides=16), box(73, 36, 15, 75, 50, 17.6, "bright"), box(71, 48, 14.6, 77, 54, 18, "lamp_amber")], swing("z", (74, 36, 20), curve(3, [(0, -110), (1.5, 110), (3, -110)], ease=True)))
    return rig((6, 5, 5), group(solids), stack, arm, test, lamp(90, 76, 56))


RIGS = {"rb_winder": winder, "rb_reducer_bench": reducer_bench, "rb_joint_line": joint_line, "rb_head_bench": head_bench, "rb_carrier_line": carrier_line, "rb_builder_line": builder_line,
        "rb_carrier_cage": carrier_cage, "rb_builder_course": builder_course, "rb_coil_printer": coil_printer, "rb_direct_joint": direct_joint}
BLOCKS = {**{f"{name}_t6": name for name in list(RIGS)[:8]}, "rb_head_hand_t6": "rb_head_bench", "rb_coil_printer_t7": "rb_coil_printer", "rb_direct_joint_t7": "rb_direct_joint"}
CELLS = "shape"
