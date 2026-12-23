"""Stations of the display plant, one block to the metre: sputter tunnel, scanning exposure bridge, wet etch line,
cell assembly line, driver bonder, light-up tester, evaporation tower and sealing line. Switchgear and desks are the shared cabinets."""

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, swing
from pack_rigs_chip import RUN, cabinet, console


def sheet(x, y, z, w=30, d=44, tex="cyan", rows=0):
    """One mother glass lying flat, `rows` screens printed along it."""
    out = [box(x, y, z, x + w, y + .6, z + d, tex)]
    for n in range(rows):
        s = d / rows
        out += [box(x + 1.4 + (w / 2) * k, y + .6, z + s * n + 1, x + w / 2 - .8 + (w / 2) * k, y + .9, z + s * (n + 1) - 1, "graphite") for k in (0, 1)]
    return out


def rollers(x0, x1, y, z0, z1, pitch=8):
    """A roller bed between two rails."""
    n = int((x1 - x0) // pitch)
    return [box(x0, y - 3, z0 - 2, x1, y, z0, "steel"), box(x0, y - 3, z1, x1, y, z1 + 2, "steel"),
            *[drum("z", (x0 + pitch * (k + .5), y - 1.4, 0), 1.2, (z0, z1), "bright", sides=8) for k in range(n)]]


def ride(period, far, stay=.35, phase=0):
    """A slow pass from the left end to the right, then out of sight below the bed and back."""
    return slide((1, 0, 0), curve(period, [(0, 0), (period * stay, far * .3), (period * .9, far), (period, 0)], phase=phase))


def coater():
    """Big glass runs through five vacuum chambers; a purple glow burns under each magnetron. 12 x 5 x 5."""
    solids = [box(0, 0, 2, 192, 4, 78, "graphite"), box(0, 4, 8, 192, 16, 72, "gray"), *rollers(0, 30, 21, 16, 64), *rollers(162, 192, 21, 16, 64),
              box(0, 4, 10, 2, 18, 70, "white"), box(190, 4, 10, 192, 18, 70, "white"), box(30, 16, 8, 162, 50, 70, "white"), box(28, 14, 5, 32, 53, 74, "steel_rivet"), box(160, 14, 5, 164, 53, 74, "steel_rivet"),
              *[box(x, 15, 6, x + 3, 52, 72, "steel_rivet") for x in (55, 82, 108, 134)], box(30, 46, 7.4, 162, 48, 8, "violet", glow=True),
              *[b for x in (43, 70, 96, 122, 148) for b in (box(x - 9, 50, 20, x + 9, 58, 62, "graphite"), drum("z", (x, 62, 0), 5, (22, 60), "copper", "bright", sides=14))],
              *[drum("y", (x, 0, 74), 4, (4, 44), "bright", sides=14) for x in (50, 77, 103, 129)], drum("x", (0, 76, 66), 3, (30, 162), "steel", sides=12),
              *[box(x, 58, 64, x + 3, 80, 68, "steel") for x in (30, 95, 159)], *console(6, 30, 12), box(8, 21, 10, 15, 38, 15, "white")]
    ports = [drum("z", (x, 32, 0), 7, (6, 8.4), "steel", hollow=5, sides=14) for x in (43, 70, 96, 122, 148)]
    plasma = group([drum("z", (x, 32, 0), 5, (6.8, 7.6), "violet", sides=14, glow=True) for x in (43, 70, 96, 122, 148)], when=RUN)
    enter = group(sheet(1, 21, 18), slide((1, 0, 0), curve(12, [(0, 0), (4, 0), (6, 30), (11.9, 30), (12, 0)])))
    leave = group(sheet(131, 21, 18, tex="violet"), slide((1, 0, 0), curve(12, [(0, 0), (6, 0), (8, 30), (11.9, 30), (12, 0)])))
    return rig((12, 5, 5), group(solids), group(ports), plasma, enter, leave, lamp(176, 21, 68))


def stepper():
    """A granite table carries the glass under a bridge of lenses that prints it stripe by stripe. 9 x 6 x 8."""
    solids = [box(0, 0, 0, 144, 5, 128, "graphite"), box(0, 5, 0, 144, 5.6, 3, "hazard"), box(10, 5.6, 12, 134, 20, 116, "stone"), box(8, 18, 10, 136, 21, 118, "gray"),
              # bridge on two granite piers
              *[box(x, 21, 46, x + 16, 62, 84, "white") for x in (4, 124)], box(4, 60, 44, 140, 78, 86, "white"), box(3, 76, 43, 141, 80, 87, "graphite"), box(4, 63, 43.4, 140, 64.6, 44, "lamp_amber", glow=True),
              # lamp house and its duct behind
              box(24, 5.6, 104, 120, 88, 128, "white"), box(26, 88, 106, 118, 91, 126, "graphite"), box(60, 80, 60, 84, 92, 124, "white"), box(59, 84, 62, 85, 86, 122, "violet", glow=True),
              *[box(30 + 22 * k, 26, 103.4, 46 + 22 * k, 70, 104.2, "vent_white") for k in range(4)], *[box(x, 5.6, 104, x + 24, 60, 128, "gray") for x in (0, 120)], *console(108, 32, 46), box(108, 21, 44, 120, 42, 47, "white"),
              # twelve lens barrels in two rows
              *[drum("y", (26 + 18.4 * k, 0, z), 7, (44, 60), "bright", "steel", sides=16) for k in range(6) for z in (56, 73)],
              *[drum("y", (26 + 18.4 * k, 0, z), 5, (38, 44), "brass", sides=16) for k in range(6) for z in (56, 73)]]
    scan = slide((0, 0, 1), curve(10, [(0, -22), (4.4, 22), (5, 22), (9.4, -22), (10, -22)]))
    table = [box(22, 21, 34, 122, 27, 94, "steel"), box(24, 27, 36, 120, 28.4, 92, "graphite")]
    glass = [s for x in (26, 74) for s in sheet(x, 28.4, 40, 44, 48, "cyan", 3)]
    beams = group([box(24 + 18.4 * k, 29, z - .6, 28 + 18.4 * k, 38, z + .6, "violet", glow=True) for k in range(6) for z in (56, 73)], when=RUN)
    return rig((9, 6, 8), group(solids), group(table + glass, scan), beams, lamp(132, 80, 60))


def etcher():
    """Glass runs level through a wet tunnel: strip, rinse, air knife, each behind its own window. 12 x 4 x 5."""
    solids = [box(0, 0, 4, 192, 4, 78, "graphite"), box(0, 4, 8, 192, 15, 74, "white"), *rollers(0, 26, 20, 16, 64), *rollers(166, 192, 20, 16, 64), box(26, 15, 8, 166, 24, 72, "ceramic"),
              box(26, 44, 8, 166, 54, 72, "white"), box(26, 24, 66, 166, 44, 72, "ceramic"), *[box(x, 24, 8, x + 4, 44, 12, "white") for x in (26, 70, 116, 162)], *[box(x, 24, 12, x + 4, 44, 66, "ceramic") for x in (26, 70, 116, 162)],
              box(26, 51, 7.4, 166, 52.4, 8, "cyan", glow=True), *[box(34 + 44 * k, 6, 7.2, 62 + 44 * k, 13, 8, "vent_white") for k in range(3)],
              *[drum("x", (0, 40, z), 1.2, (30, 162), "copper", sides=8) for z in (24, 40, 56)], drum("x", (0, 58, 64), 3.4, (26, 166), "ceramic", sides=12),
              *[drum("y", (x, 0, 68), 6, (54, 64), "white", "graphite", sides=14) for x in (48, 96, 144)], *console(8, 30, 14), box(10, 20, 12, 17, 38, 17, "white"),
              *[drum("y", (x, 0, 76), 2.4, (4, 54), "ceramic", sides=10) for x in (40, 60, 106, 150)]]
    bath = group([box(30, 24, 14, 70, 25, 66, "green", glow=True), box(74, 24, 14, 116, 25, 66, "cyan", glow=True)])
    spray = [p for x in (42, 58, 86, 104) for p in puffs((x, 38, 22), -10, 3, 1.2, 1.4, "puff", (0, 1))]
    first = group(sheet(-30, 26.4, 18, 32, 44, "violet"), slide((1, 0, 0), curve(14, [(0, 30), (14, 192)])), when=RUN)
    rest = group(sheet(80, 26.4, 18, 32, 44, "violet"), when=["idle", "fault"])
    return rig((12, 4, 5), group(solids), bath, *spray, first, rest, lamp(178, 20, 68))


def cell_line():
    """An arm lays one glass over another, a nozzle fills them drop by drop, and a wheel cuts out the screens. 13 x 4 x 6."""
    solids = [box(0, 0, 2, 208, 4, 94, "graphite"), *cabinet(0, 4, 12, 208, 20, 84), *rollers(0, 208, 24, 24, 72, 10),
              # drop filling gantry
              *[box(26, 20, z, 32, 50, z + 5, "white") for z in (14, 77)], box(25, 48, 12, 33, 56, 84, "white"), box(24.6, 51, 13, 25, 52.6, 83, "cyan", glow=True),
              # vacuum joining press
              *[box(x, 20, z, x + 6, 58, z + 6, "steel") for x in (78, 128) for z in (12, 78)], box(76, 56, 10, 136, 63, 86, "white"), box(75.6, 59, 9.6, 136.4, 60.4, 10.2, "violet", glow=True), drum("y", (106, 0, 48), 9, (50, 56), "bright", sides=18),
              # cutting gantry
              *[box(164, 20, z, 169, 46, z + 5, "white") for z in (14, 77)], box(163, 44, 12, 170, 51, 84, "white"), box(0, 20, 84, 208, 44, 94, "white"), *[box(10 + 40 * k, 24, 83.4, 40 + 40 * k, 40, 84.2, "vent_white") for k in range(5)],
              *console(184, 32, 15), box(186, 20, 13, 193, 40, 18, "white"), box(44, 44, 88, 160, 48, 94, "gray")]
    nozzle = group([box(26, 34, 44, 32, 48, 52, "graphite"), drum("y", (29, 0, 48), 1.6, (28, 34), "brass", sides=8), box(28.6, 25.2, 47.6, 29.4, 28, 48.4, "light", glow=True)], slide((0, 0, 1), curve(4, [(0, -20), (2, 20), (4, -20)], ease=True)))
    lid = [box(82, 40, 18, 130, 46, 78, "bright"), box(80, 46, 16, 132, 49, 80, "steel_rivet"), box(84, 38.6, 24, 128, 39.4, 72, "violet")]
    press = group(lid, slide((0, 1, 0), curve(8, [(0, 0), (2, 0), (3, -12), (6, -12), (7, 0), (8, 0)], ease=True)))
    wheel = group([box(164, 34, 44, 169, 44, 52, "graphite"), drum("x", (0, 29.6, 48), 4, (165.6, 167.4), "bright", sides=14)], slide((0, 0, 1), curve(3, [(0, -20), (1.5, 20), (3, -20)], ease=True)))
    first, joined = sheet(4, 24, 26), [*sheet(90, 24, 26), *sheet(90, 24.8, 26, tex="violet")]
    cut = [b for a in range(2) for c in range(3) for b in (box(174 + 15 * a, 24, 27 + 15 * c, 187 + 15 * a, 25.4, 40 + 15 * c, "graphite"), box(175 + 15 * a, 25.4, 28 + 15 * c, 186 + 15 * a, 25.7, 39 + 15 * c, "violet"))]
    return rig((13, 4, 6), group(solids), nozzle, press, wheel, group(first, slide((1, 0, 0), curve(8, [(0, 0), (6, 8), (7.9, 40), (8, 0)]))), group(joined), group(cut), lamp(200, 44, 90))


def bonder():
    """A row of heads presses driver chips along the edge of each screen, then the light sheet goes on. 8 x 4 x 4."""
    solids = [*cabinet(0, 0, 8, 128, 18, 64), *rollers(0, 128, 22, 16, 44), box(0, 18, 52, 128, 58, 64, "white"), box(0, 54, 14, 128, 62, 64, "white"), box(1, 62, 15, 127, 64, 63, "graphite"), *[box(x, 18, 48, x + 4, 54, 52, "steel") for x in (0, 41, 83, 124)],
              box(0, 56, 13.4, 128, 57.4, 14, "cyan", glow=True), box(4, 53, 20, 124, 54, 22, "light", glow=True), box(6, 46, 40, 122, 50, 48, "gray"), *console(8, 32, 11), box(10, 18, 10, 17, 38, 14, "white"),
              *[drum("x", (0, 42, 46), 6, (x, x + 3), "copper", "bright", sides=16) for x in (30, 60, 90)]]
    heads = [group([box(x, 34, 34, x + 8, 46, 42, "graphite"), box(x + 1, 27, 36, x + 7, 34, 40, "brass")], slide((0, 1, 0), curve(3, [(0, 0), (.6, 0), (1, -3), (1.8, -3), (2.2, 0), (3, 0)], ease=True, phase=.4 * k))) for k, x in enumerate((28, 46, 64, 82, 100))]
    screens = [group([box(x, 22, 18, x + 20, 23.4, 42, "graphite"), box(x + 1, 23.4, 19, x + 19, 23.8, 38, "violet" if x < 60 else "cyan"), *[box(x + 2.4 + 4.4 * k, 23.4, 39, x + 4.8 + 4.4 * k, 24, 41.4, "copper") for k in range(4)]]) for x in (4, 30, 56, 82, 106)]
    return rig((8, 4, 4), group(solids), screens, *heads, lamp(120, 60, 11))


def tester():
    """Finished screens stand in a dark hood and run through plain colours while a camera looks at each. 7 x 4 x 4."""
    solids = [*cabinet(0, 0, 10, 112, 16, 64), box(0, 16, 50, 112, 58, 64, "graphite"), box(0, 54, 12, 112, 61, 64, "white"), box(1, 61, 13, 111, 63, 63, "graphite"), *[box(x, 16, 14, x + 4, 54, 50, "white") for x in (0, 78, 108)],
              box(0, 57, 11.4, 112, 58.4, 12, "lamp_amber", glow=True), box(4, 16, 44, 78, 20, 50, "steel"), *console(88, 34, 16), box(82, 16, 18, 108, 42, 50, "white"), box(84, 18, 17.4, 106, 29, 18.2, "vent_white")]
    screens, period = [], 6
    for k, x in enumerate((7, 31, 55)):
        screens.append(group([box(x, 20, 45, x + 21, 38, 47, "graphite")]))
        # the lit face slides forward out of the frame, one colour after another
        for n, tex in enumerate(("red", "lamp_green", "screen")):
            keys = [(0, -.8 if n == 0 else 0), (1.99, -.8 if n == 0 else 0), (2, -.8 if n == 1 else 0), (3.99, -.8 if n == 1 else 0), (4, -.8 if n == 2 else 0), (5.99, -.8 if n == 2 else 0), (6, -.8 if n == 0 else 0)]
            screens.append(group([box(x + 1, 21, 45.2, x + 20, 37, 45.8, tex, glow=True)], slide((0, 0, 1), curve(period, keys, phase=k * .7)), when=RUN))
        screens.append(group([box(x + 1, 21, 44.6, x + 20, 37, 45, "screen")], when=["idle", "fault"]))
    camera = group([box(36, 46, 20, 46, 54, 30, "graphite"), drum("z", (41, 49, 0), 3, (30, 35), "bright", "cyan", sides=12)], slide((1, 0, 0), curve(6, [(0, -24), (1.6, -24), (2, 0), (3.6, 0), (4, 24), (5.6, 24), (6, -24)], ease=True)))
    rail = group([box(4, 50, 22, 78, 54, 28, "steel")])
    return rig((7, 4, 4), group(solids), rail, camera, *screens, lamp(104, 61, 40))


def evaporator():
    """Steel vessels round a transfer hub: glass hangs face down while the light layers rise from hot boats. 11 x 6 x 9."""
    hub = (88, 0, 74)
    solids = [box(0, 0, 0, 176, 4, 144, "graphite"), box(0, 4, 0, 176, 4.8, 3, "hazard"), drum("y", hub, 26, (4, 60), "bright", sides=24), drum("y", hub, 27.4, (56, 60), "steel_rivet", sides=24), drum("y", hub, 27.4, (18, 22), "steel_rivet", sides=24), drum("y", hub, 12, (60, 68), "graphite", sides=20)]
    vessels = ((30, 40), (30, 108), (146, 40), (146, 108))
    for x, z in vessels:
        solids += [box(x - 26, 4, z - 24, x + 26, 18, z + 24, "gray"), box(x - 24, 18, z - 22, x + 24, 66, z + 22, "bright"), box(x - 26, 40, z - 24, x + 26, 44, z + 24, "steel_rivet"), box(x - 25, 64, z - 23, x + 25, 70, z + 23, "steel_rivet"),
                   drum("y", (x, 0, z), 11, (70, 84), "white", "steel", sides=18), drum("y", (x, 0, z), 7, (84, 94), "graphite", sides=14),
                   box(min(x, 88) + 20, 26, z - 9 + (8 if z < 74 else -8), max(x, 88) - 20, 48, z + 9 + (8 if z < 74 else -8), "steel")]
    solids += [box(58, 4, 2, 118, 40, 44, "white"), box(60, 40, 4, 116, 43, 42, "graphite"), *console(82, 20, 4), box(64, 8, 1.4, 78, 34, 2.4, "vent_white"), box(58, 36, 1.4, 118, 37.6, 2, "violet", glow=True),
               box(62, 4, 116, 114, 70, 143, "white"), *[box(66 + 16 * k, 10, 142.6, 78 + 16 * k, 60, 144, "vent_white") for k in range(3)], *[drum("x", (0, y, 128), 3, (50, 126), "copper", sides=10) for y in (76, 84)], *[box(x, 70, 124, x + 3, 90, 132, "steel") for x in (62, 111)]]
    ports = [drum("z", (x, 30, 0), 8, (14, 18.4), "steel", hollow=6, sides=16) for x in (30, 146)]
    boats = group([b for x in (30, 146) for b in (drum("z", (x, 30, 0), 6, (16.4, 17.4), "hot", sides=16, glow=True), box(x - 25, 60, 15.4, x + 25, 61.4, 16, "violet", glow=True))], when=RUN)
    pumps = [group([drum("y", (x, 0, z), 7.4, (94, 96), "cyan", "steel", sides=6)], spin("y", (x, 0, z), 2), when=RUN) for x, z in vessels]
    arm = group([box(84, 68, 46, 92, 71, 74, "lamp_amber"), drum("y", hub, 6, (68, 73), "steel", sides=14)], swing("y", (88, 0, 74), curve(16, [(0, -50), (4, -50), (6, 50), (10, 50), (12, 130), (14, 130), (16, -50)], ease=True)), when=RUN)
    return rig((11, 6, 9), group(solids), group(ports), boats, *pumps, arm, lamp(112, 43, 30))


def sealer():
    """A film rolls down over the glowing glass, a hot drum seals it, and a laser cuts the thin screens apart. 10 x 4 x 5."""
    solids = [*cabinet(0, 0, 8, 160, 18, 74), *rollers(0, 160, 22, 18, 62, 10), *[box(x, 18, z, x + 5, 60, z + 5, "white") for x in (36, 92) for z in (10, 65)], *[box(34, 56, z, 99, 63, z + 8, "white") for z in (8, 64)], box(33.6, 59, 7.4, 99.4, 60.4, 8, "cyan", glow=True),
              *[box(118, 18, z, 124, 48, z + 5, "white") for z in (10, 65)], box(116, 46, 8, 126, 54, 74, "white"), box(0, 18, 74, 160, 40, 80, "white"), *console(140, 30, 12), box(142, 18, 10, 149, 38, 15, "white"), box(4, 22, 73.6, 30, 36, 74.2, "vent_white")]
    turning = [group([drum("z", (x, y, 0), r, (15, 65), tex, "steel", sides=16)], spin("z", (x, y, 40), t), when=RUN) for x, y, r, tex, t in ((50, 50, 7, "white", 6), (82, 50, 5, "ceramic", 4), (66, 28.6, 5.4, "copper", 3))]
    still = group([s for x, y, r, tex in ((50, 50, 7, "white"), (82, 50, 5, "ceramic"), (66, 28.6, 5.4, "copper")) for s in [drum("z", (x, y, 0), r, (15, 65), tex, "steel", sides=16)]], when=["idle", "fault"])
    film = group([box(57, 28, 16, 57.6, 50, 64, "light"), box(75, 28, 16, 75.6, 50, 64, "light")])
    beam = group([box(120.4, 23, 39.4, 121.6, 46, 40.6, "red", glow=True)], slide((0, 0, 1), curve(2, [(0, -20), (1, 20), (2, -20)])), when=RUN)
    head = group([box(117, 40, 36, 125, 46, 44, "graphite")], slide((0, 0, 1), curve(2, [(0, -20), (1, 20), (2, -20)])))
    glass = group(sheet(2, 22, 20, 30, 40, "red", 3), slide((1, 0, 0), curve(8, [(0, 0), (3, 0), (7.9, 84), (8, 0)])), when=RUN)
    rest = group(sheet(2, 22, 20, 30, 40, "red", 3), when=["idle", "fault"])
    done = [box(130 + 14 * a, 22, 21 + 13 * c, 142 + 14 * a, 22.6, 32 + 13 * c, "red" if (a + c) % 2 else "violet", glow=True) for a in range(2) for c in range(3)]
    return rig((10, 4, 5), group(solids), *turning, still, film, head, beam, glass, rest, group(done), lamp(96, 60, 12))


RIGS = {"dp_coater": coater, "dp_stepper": stepper, "dp_etcher": etcher, "dp_cell_line": cell_line, "dp_bonder": bonder, "dp_tester": tester,
        "dp_evaporator": evaporator, "dp_sealer": sealer}
BLOCKS = {"dp_coater_t5": "dp_coater", "dp_stepper_t5": "dp_stepper", "dp_etcher_t5": "dp_etcher", "dp_cell_line_t5": "dp_cell_line", "dp_bonder_t5": "dp_bonder",
          "dp_tester_t5": "dp_tester", "dp_evaporator_t6": "dp_evaporator", "dp_sealer_t6": "dp_sealer", "dp_bonder_t6": "dp_bonder"}
CELLS = "shape"
