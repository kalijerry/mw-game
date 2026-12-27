"""The steam-age woodworking yard: a charring retort, a drying kiln, a veneer lathe, a hot press and a pressure tank.

All stand on the ground with their fronts to the north."""
from pack_rig_kit import box, drum, group, puffs, rig
from pack_rigs_works import RUN


def wood_retort():
    """A sealed iron drum lying in a brick hearth, its gas pipe led back down to the fire."""
    still = [box(1, 0, 2, 31, 14, 30, "brick", up="stone"), drum("x", (0, 22, 16), 9, (2, 30), "cast_rivet", "graphite", sides=14),
             drum("y", (24, 0, 16), 2, (30, 40), "cast", sides=8), box(10, 2, 1, 22, 10, 2, "cast_rivet")]
    fire = [box(12, 3, .6, 20, 8, 1, "hot", glow=True)]
    return rig((2, 3, 2), group(still), group(fire, when=RUN), *puffs((24, 40, 16), 8, 3, 2, 3, tex="smoke", drift=(2, -1)))


def lumber_kiln():
    """A brick shed with stickered boards showing through its open front."""
    walls = [box(0, 0, 26, 48, 28, 32, "brick"), box(0, 0, 2, 4, 28, 26, "brick"), box(44, 0, 2, 48, 28, 26, "brick"), box(0, 28, 2, 48, 32, 32, "brick", up="stone")]
    stack = [box(8, y, 6, 40, y + 3, 22, "timber") for y in (2, 8, 14, 20)]
    return rig((3, 2, 2), group([*walls, *stack]), *puffs((24, 32, 16), 8, 3, 2, 3, tex="puff"))


def veneer_lathe():
    """A log turning against a long blade, the thin sheet running off the back."""
    still = [box(2, 0, 4, 7, 16, 28, "cast_rivet"), box(25, 0, 4, 30, 16, 28, "cast_rivet"), box(7, 8, 18, 25, 10, 21, "bright")]
    log = [drum("x", (0, 16, 12), 5, (7, 25), "timber", "brass", sides=12)]
    return rig((2, 2, 2), group(still), group(log))


def hot_press():
    """Two heated platens between four columns."""
    still = [box(2, 0, 2, 30, 8, 30, "cast_rivet"), *[box(x, 8, z, x + 3, 30, z + 3, "bright") for x in (3, 26) for z in (3, 26)], box(2, 30, 2, 30, 36, 30, "cast", up="graphite")]
    platens = [box(6, 14, 6, 26, 17, 26, "graphite"), box(6, 22, 6, 26, 25, 26, "graphite")]
    heat = [box(8, 17, 7, 24, 18, 25, "hot", glow=True)]
    return rig((2, 3, 2), group([*still, *platens]), group(heat, when=RUN))


def pressure_impregnator():
    """A long banded pressure tank with a round door, and the rails the timber rides in on."""
    still = [drum("x", (0, 16, 16), 11, (6, 46), "cast_rivet", "graphite", sides=16), *[drum("x", (0, 16, 16), 11.6, (x, x + 2), "brass", sides=16) for x in (12, 26, 40)],
             *[box(x, 0, 8, x + 4, 7, 24, "brick") for x in (8, 36)], *[box(0, 0, z, 8, 1.5, z + 2, "steel") for z in (10, 20)], drum("y", (30, 0, 16), 2, (27, 34), "brass", sides=8)]
    return rig((3, 2, 2), group(still))


RIGS = {name: make for name, make in (("wood_retort", wood_retort), ("lumber_kiln", lumber_kiln), ("veneer_lathe", veneer_lathe), ("hot_press", hot_press), ("pressure_impregnator", pressure_impregnator))}
BLOCKS = {name: name for name in RIGS}
