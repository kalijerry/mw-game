"""Workshops from the stone to the iron age, and the hand-fed ore dressing gear that follows them.

One block each, except the three larger ore machines. All stand on the ground with their fronts to the north."""
from pack_rig_kit import box, curve, drum, gear, group, puffs, rig, slide, spin, swing, wheel
from pack_rigs_works import RUN


def moving(solids, op):
    """Parts that move while the machine runs and rest in place otherwise."""
    return [group(solids, op, when=RUN), group(solids, when=["idle", "fault"])]


def legs(x0, x1, z0, z1, top, tex="timber", thick=2):
    return [box(x, 0, z, x + thick, top, z + thick, tex) for x in (x0, x1 - thick) for z in (z0, z1 - thick)]


def trough(x0, y0, z0, x1, y1, z1, tex):
    """An open box: a floor and four walls."""
    return [box(x0, y0, z0, x1, y0 + 1, z1, tex), box(x0, y0, z0, x1, y1, z0 + 1, tex), box(x0, y0, z1 - 1, x1, y1, z1, tex),
            box(x0, y0, z0 + 1, x0 + 1, y1, z1 - 1, tex), box(x1 - 1, y0, z0 + 1, x1, y1, z1 - 1, tex)]


def bone_bench():
    """A low plank bench with a stone anvil, bones laid out and a bow drill that twirls."""
    still = [*legs(1, 15, 3, 13, 7), box(0, 7, 2, 16, 9, 14, "timber"), box(2, 9, 8, 7, 11, 12, "stone"),
             box(9, 9, 4, 15, 10, 5.5, "ceramic"), box(8.5, 9, 3.6, 10, 10.4, 6, "ceramic"), box(10, 9, 10, 15, 10, 11.5, "ceramic"), box(1, 9, 3, 6, 10, 4, "darkwood")]
    drill = [drum("y", (12, 0, 8), .7, (9, 15), "darkwood", sides=6), box(10, 14, 7.5, 14, 15, 8.5, "stone")]
    return rig((1, 1, 1), group(still), moving(drill, spin("y", (12, 0, 8), 800)))


def tanning_vat():
    """A staved vat of bark liquor with a hide on a frame behind it."""
    at = (8, 0, 7)
    still = [drum("y", at, 6.5, (0, 9), "darkwood", "water", sides=14), drum("y", at, 6.9, (2, 3), "graphite", hollow=6, sides=14), drum("y", at, 6.9, (7, 8), "graphite", hollow=6, sides=14),
             box(1, 0, 14, 2.5, 16, 15.5, "timber"), box(13.5, 0, 14, 15, 16, 15.5, "timber"), box(1, 14, 14, 15, 15.5, 15.5, "timber"), box(3.5, 4, 14.4, 12.5, 13, 15, "bronze")]
    paddle = [box(7.4, 8, 6.4, 8.6, 15, 7.6, "timber"), box(5, 8, 6.6, 11, 10, 7.4, "timber")]
    return rig((1, 1, 1), group(still), moving(paddle, spin("y", at, 2600)))


def lime_pit():
    """A stone-lined pit of slaked lime with a long hoe."""
    still = [*trough(0, 0, 0, 16, 5, 16, "stone"), box(2, 1, 2, 14, 3.5, 14, "white"), box(1, 5, 1, 4, 7, 4, "stone"), box(12, 5, 12, 15, 8, 15, "white")]
    hoe = [box(7.4, 4, 6, 8.6, 13, 7.2, "timber", turn=("x", 20, (8, 4, 6.6))), box(5.5, 2.5, 5, 10.5, 4.5, 6.5, "darkwood")]
    return rig((1, 1, 1), group(still), moving(hoe, slide((0, 0, 1), curve(1800, [(0, 0), (900, 6), (1800, 0)], ease=True))))


def lime_kiln():
    """A squat stone beehive with a stoke hole and white crust round its mouth."""
    at = (8, 0, 8)
    still = [drum("y", at, 7.6, (0, 6), "stone", sides=14), drum("y", at, 6.4, (6, 11), "stone", sides=14), drum("y", at, 4.6, (11, 13), "stone", "soot", sides=12),
             drum("y", at, 4.8, (13, 14.5), "white", "soot", hollow=3, sides=12), box(5, 0, 0, 11, 6, 2, "graphite")]
    fire = [box(6, 1, -.2, 10, 4, .2, "hot", glow=True)]
    return rig((1, 1, 1), group(still), group(fire, when=RUN), *puffs((8, 15, 8), 9, 3, 3, 2, tex="puff"))


def bloomery():
    """A waisted clay shaft with a pair of hide bellows pumping at its side."""
    at = (6, 0, 9)
    still = [drum("y", at, 5.6, (0, 5), "brick", sides=12), drum("y", at, 4.4, (5, 11), "brick", sides=12), drum("y", at, 3.4, (11, 16), "brick", "soot", sides=12),
             drum("y", at, 3.8, (13, 14), "graphite", sides=12), box(3.5, 0, 2.6, 8.5, 5, 4, "soot"), drum("x", (0, 3, 9), 1, (10, 12), "cast", sides=8), box(12, 0, 5, 16, 1.5, 13, "timber")]
    bellows = [box(12, 3, 5.5, 16, 4, 12.5, "timber"), box(12.5, 2.2, 6, 15.5, 3, 12, "bronze")]
    fire = [box(4.5, 1, 2.3, 7.5, 3.5, 2.7, "hot", glow=True)]
    pump = slide((0, 1, 0), curve(900, [(0, 0), (450, 3), (900, 0)], ease=True))
    return rig((1, 1, 1), group(still), group(bellows, pump), group(fire, when=RUN), *puffs((6, 16, 9), 8, 3, 2, 2, tex="smoke"))


def crucible_furnace():
    """A round brick hearth sunk round a graphite pot, with tongs resting beside it."""
    at = (8, 0, 8)
    still = [drum("y", at, 7.4, (0, 9), "brick", sides=14), drum("y", at, 7.8, (8, 9.5), "graphite", hollow=5.6, sides=14),
             drum("y", at, 3.8, (9, 14), "graphite", sides=12), drum("y", at, 4.2, (12.5, 14), "graphite", hollow=3, sides=12),
             box(5.5, 1, 0, 10.5, 5, 1.2, "graphite"), box(14, 0, 1, 15, 13, 2, "steel", turn=("z", 12, (14.5, 0, 1.5)))]
    melt = [drum("y", at, 3, (13.2, 13.8), "hot", glow=True, sides=12), box(6.5, 2, -.3, 9.5, 4, .1, "fire", glow=True)]
    return rig((1, 1, 1), group(still), group(melt, when=RUN))


def wheel_blast():
    """A water wheel cranking a box bellows into a small furnace."""
    still = [box(9, 0, 4, 16, 10, 14, "brick"), box(10.5, 10, 6, 14.5, 14, 12, "brick", up="soot"), box(0, 0, 13, 2, 9, 15, "timber"), box(4, 0, 4, 9, 5, 12, "darkwood"), box(0, 0, 0, 9, 1, 4, "water")]
    rod = [box(3, 6, 7, 9, 7, 9, "timber")]
    fire = [box(10.5, 2, 3.6, 14, 5, 4.2, "hot", glow=True)]
    push = slide((1, 0, 0), curve(1600, [(0, 0), (800, 2), (1600, 0)], ease=True))
    return rig((1, 1, 1), group(still), group(wheel("x", (0, 9, 8), 7, (1, 3), "darkwood", "timber", spokes=8), spin("x", (2, 9, 8), 3200), always=True),
               moving(rod, push), group(fire, when=RUN), *puffs((12.5, 14, 9), 6, 3, 2, 2, tex="smoke"))


def shaft_workshop():
    """A bench under a line shaft: the shaft turns a grindstone below."""
    still = [box(0, 0, 6, 2, 16, 10, "timber"), box(14, 0, 6, 16, 16, 10, "timber"), box(2, 6, 2, 14, 8, 14, "timber"), *legs(2, 14, 2, 14, 6), box(3, 8, 3, 6, 9.5, 8, "steel")]
    shaft = [drum("x", (0, 14, 8), 1, (0, 16), "steel", sides=8), drum("x", (0, 14, 8), 2.5, (9, 11), "darkwood", sides=10), *gear("x", (0, 14, 8), 2, (4, 5.5), "bronze")]
    stone = [drum("x", (0, 10.5, 9), 2.8, (9, 11), "stone", "graphite", sides=12), drum("x", (0, 10.5, 9), .7, (8, 12), "steel", sides=8)]
    return rig((1, 1, 1), group(still), group(shaft, spin("x", (0, 14, 8), 1200), always=True), moving(stone, spin("x", (0, 10.5, 9), 700)))


def shaker(x0, x1, z0, z1, y, mesh, travel=1.5, period=420):
    deck = [*trough(x0, y, z0, x1, y + 2.5, z1, "timber"), box(x0 + 1, y + 1, z0 + 1, x1 - 1, y + 1.6, z1 - 1, mesh), box(x0 + 3, y + 1.6, z0 + 3, x0 + 6, y + 3, z0 + 6, "ore"), box(x1 - 6, y + 1.6, z1 - 7, x1 - 4, y + 2.6, z1 - 5, "ore")]
    return moving(deck, slide((1, 0, 0), curve(period, [(0, 0), (period / 4, travel), (period * 3 / 4, -travel), (period, 0)])))


def sieve():
    """A mesh tray slung between posts over a catch box."""
    still = [*legs(0, 16, 1, 15, 13), *trough(3, 0, 3, 13, 4, 13, "darkwood"), box(0, 12, 1, 16, 13, 2, "timber"), box(0, 12, 14, 16, 13, 15, "timber")]
    return rig((1, 1, 1), group(still), shaker(2.5, 13.5, 3, 13, 7, "vent"))


def sieve_t2():
    """Two iron-framed decks, one over the other."""
    still = [*legs(0, 16, 1, 15, 16, "steel_rivet", 1.5), *trough(3, 0, 3, 13, 3, 13, "steel")]
    return rig((1, 1, 1), group(still), shaker(2.5, 13.5, 3, 13, 5, "vent"), shaker(2.5, 13.5, 3, 13, 11, "vent_white", -1.5))


def shaking_table_t2():
    """A sloped ribbed table jerked from one end by an eccentric."""
    still = [*legs(2, 16, 1, 15, 7, "steel_rivet"), box(0, 0, 5, 3, 11, 11, "cast_rivet"), box(1, 6, 1, 3, 7, 3, "water")]
    riffles = [box(3, 8, 1, 16, 9, 15, "green_rivet"), *[box(4, 9, 3 + 3 * k, 15, 9.6, 3.8 + 3 * k, "darkwood") for k in range(4)], box(12, 9, 2, 15, 9.8, 5, "ore")]
    jerk = slide((1, 0, 0), curve(500, [(0, 0), (350, -1.2), (500, 0)]))
    return rig((1, 1, 1), group(still), moving(riffles, jerk), moving(wheel("z", (1.5, 9, 0), 2.5, (3.5, 4.8), "cast", "bright", spokes=4, sides=10), spin("z", (1.5, 9, 0), 500)))


def jig_t3():
    """Two water boxes side by side whose pistons pulse out of step, with a screw lifting the heavies."""
    still = [box(1, 0, 3, 31, 4, 29, "graphite"), *trough(2, 4, 4, 16, 18, 24, "green_rivet"), *trough(16, 4, 4, 30, 18, 24, "green_rivet"),
             box(3, 5, 5, 15, 15, 23, "water"), box(17, 5, 5, 29, 15, 23, "water"), box(2, 18, 25, 30, 24, 29, "steel_rivet"), box(4, 24, 25, 6, 30, 29, "steel_rivet"), box(26, 24, 25, 28, 30, 29, "steel_rivet"),
             drum("x", (0, 29, 27), 1.2, (3, 29), "bright", sides=8)]
    pistons = []
    for k, x in enumerate((9, 23)):
        rod = [drum("y", (x, 0, 14), 1.2, (16, 28), "steel", sides=8), box(x - 5, 14, 9, x + 5, 16, 19, "cast")]
        pistons += moving(rod, slide((0, 1, 0), curve(900, [(0, 0), (450, 3), (900, 0)], ease=True, phase=450 * k)))
    screw = [drum("x", (0, 3, 1.5), 1.5, (2, 30), "cast_rivet", "bright", sides=8)]
    return rig((2, 2, 2), group(still), *pistons, moving(screw, spin("x", (0, 3, 1.5), 900)))


def flotation_t3():
    """A row of froth cells, each stirred from above."""
    still = [box(1, 0, 3, 47, 3, 29, "graphite")]
    stir, froth = [], []
    for k in range(3):
        x = 8 + 16 * k
        still += [*trough(x - 7, 3, 5, x + 7, 19, 27, "steel_rivet"), box(x - 6, 4, 6, x + 6, 15, 26, "water"), box(x - 2, 24, 13, x + 2, 29, 19, "green_rivet"), box(x - 1, 22, 26, x + 1, 24, 28, "steel")]
        froth.append(box(x - 6, 15, 6, x + 6, 17, 26, "froth"))
        stir += moving([drum("y", (x, 0, 16), 1, (8, 24), "bright", sides=8), box(x - 4, 9, 15.4, x + 4, 11, 16.6, "cast")], spin("y", (x, 0, 16), 700 + 90 * k))
    still += [box(1, 22, 27, 47, 24, 29, "steel_rivet"), box(1, 22, 3, 47, 24, 5, "steel_rivet"), *[box(x, 3, z, x + 1.5, 22, z + 2, "steel_rivet") for x in (1, 45.5) for z in (3, 27)]]
    return rig((3, 2, 2), group(still), group(froth, when=RUN), *stir)


def roaster_t3():
    """A brick hearth drum turning slowly over its fire, with a stack at one end."""
    at = (0, 16, 16)
    still = [box(2, 0, 6, 30, 7, 26, "brick"), box(3, 7, 7, 7, 11, 25, "cast"), box(21, 7, 7, 25, 11, 25, "cast"), box(26, 7, 8, 32, 22, 24, "brick"),
             drum("y", (29, 0, 16), 3, (22, 31), "brick", "soot", sides=10)]
    kiln = [drum("x", at, 9, (2, 26), "cast_rivet", "graphite", sides=16), *[drum("x", at, 9.8, (x, x + 2), "brass", sides=16) for x in (5, 21)],
            *gear("x", at, 9.4, (13, 15), "graphite", teeth=12)]
    fire = [box(8, 2, 5.4, 20, 6, 6, "hot", glow=True)]
    return rig((2, 2, 2), group(still), moving(kiln, spin("x", at, 6000)), group(fire, when=RUN), *puffs((29, 31, 16), 8, 3, 3, 2, tex="smoke"))


ICONS = True  # items show the rig itself rather than the shared shell and emblem
RIGS = {make.__name__: make for make in (bone_bench, tanning_vat, lime_pit, lime_kiln, bloomery, crucible_furnace, wheel_blast, shaft_workshop,
                                          sieve, sieve_t2, shaking_table_t2, jig_t3, flotation_t3, roaster_t3)}
BLOCKS = {name: name for name in RIGS}
