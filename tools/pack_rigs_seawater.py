"""Seawater and bittern works: intake and outfall pumps, the open ponds, evaporator, still, membrane rack,
reaction tank, stripping tower and adsorption columns. One block is about a metre."""
from pack_rig_kit import box, drum, group, puffs, rig
from pack_rigs_works import RUN


def sea_intake():
    """A pump house on a plinth, its screened suction pipe reaching down the front."""
    still = [box(1, 0, 10, 31, 8, 31, "brick", up="stone"), box(4, 8, 14, 28, 24, 30, "gray", up="steel"),
             drum("z", (16, 6, 0), 4, (1, 14), "cast_rivet", "graphite", sides=12), drum("y", (16, 0, 24), 3, (24, 32), "bright", sides=8)]
    rotor = [drum("z", (16, 16, 0), 5, (12, 14), "bright", "cast", sides=8)]
    return rig((2, 2, 2), group(still), group(rotor))


def sea_outfall():
    """A concrete headwall with one wide pipe pointing out of it."""
    return rig((1, 1, 1), group([box(1, 0, 10, 15, 12, 15, "stone"), drum("z", (8, 5, 0), 4, (1, 10), "cast_rivet", "graphite", sides=12)]))


def pond(liquid, piles):
    walls = [box(0, 0, 0, 48, 5, 3, "brick"), box(0, 0, 45, 48, 5, 48, "brick"), box(0, 0, 3, 3, 5, 45, "brick"),
             box(45, 0, 3, 48, 5, 45, "brick"), box(3, 0, 3, 45, 3, 45, liquid)]
    return rig((3, 1, 3), group([*walls, *piles]))


def salt_pan():
    """A shallow brick-walled pond of pale water with gypsum crusting along one bank."""
    return pond("steel", [box(x, 3, 5, x + 5, 4.5, 9, "gray") for x in (6, 18, 30)])


def crystal_pan():
    """A second pond where the salt is raked into heaps."""
    return pond("gray", [box(x, 3, z, x + 8, 9, z + 8, "bright") for x, z in ((8, 8), (30, 14), (16, 30))])


def sea_evaporator():
    """Two squat steam-jacketed pans under vapour hoods."""
    still = [box(2, 0, 4, 46, 6, 28, "cast_rivet"), *[drum("y", (x, 0, 16), 9, (6, 24), "bright", "steel", sides=14) for x in (13, 35)],
             drum("x", (0, 28, 16), 2, (10, 38), "brass", sides=8)]
    return rig((3, 2, 2), group(still), *puffs((24, 30, 16), 8, 3, 2, 3, tex="puff"))


def sea_distiller():
    """A tall banded column with a condenser drum beside it."""
    still = [box(2, 0, 2, 46, 4, 30, "cast_rivet"), drum("y", (15, 0, 16), 9, (4, 58), "bright", "steel", sides=14),
             *[drum("y", (15, 0, 16), 9.6, (y, y + 2), "brass", sides=14) for y in (18, 34, 50)],
             drum("x", (0, 20, 16), 7, (27, 45), "gray", "steel", sides=12), box(22, 40, 14, 34, 43, 18, "brass")]
    return rig((3, 4, 2), group(still))


def ro_unit():
    """A rack of membrane tubes with a high-pressure pump at one end."""
    still = [box(2, 0, 4, 46, 3, 28, "cast_rivet"), *[box(x, 3, z, x + 2, 30, z + 2, "steel") for x in (4, 30) for z in (6, 24)],
             *[drum("x", (0, y, z), 3, (3, 33), "gray", "bright", sides=10) for y in (8, 17, 26) for z in (10, 22)],
             box(36, 3, 10, 45, 14, 22, "green")]
    return rig((3, 2, 2), group(still))


def brine_reactor():
    """An open settling tank with a slow paddle."""
    still = [box(2, 0, 2, 30, 14, 30, "cast_rivet", up="graphite"), box(2, 26, 15, 30, 29, 17, "steel"),
             box(2, 14, 14, 4, 26, 18, "steel"), box(28, 14, 14, 30, 26, 18, "steel")]
    paddle = [box(15, 14, 15, 17, 26, 17, "bright"), box(8, 15, 15, 24, 17, 17, "bright")]
    return rig((2, 2, 2), group(still), group(paddle))


def bromine_stripper():
    """A narrow brick-footed tower that gives off a brown-orange vent."""
    still = [box(2, 0, 2, 30, 8, 30, "brick"), drum("y", (16, 0, 16), 8, (8, 56), "cast_rivet", "graphite", sides=14),
             *[drum("y", (16, 0, 16), 8.6, (y, y + 2), "copper", sides=14) for y in (20, 36)],
             drum("x", (0, 50, 16), 2, (22, 31), "copper", sides=8)]
    return rig((2, 4, 2), group(still))


def lithium_column():
    """Three slim columns of adsorbent fed from a shared header."""
    still = [box(2, 0, 6, 46, 4, 26, "cast_rivet"), *[drum("y", (x, 0, 16), 6, (4, 40), "bright", "steel", sides=12) for x in (10, 24, 38)],
             drum("x", (0, 44, 16), 2, (8, 40), "brass", sides=8), *[box(x - 1, 40, 15, x + 1, 44, 17, "brass") for x in (10, 24, 38)]]
    return rig((3, 3, 2), group(still))


RIGS = {make.__name__: make for make in (sea_intake, sea_outfall, salt_pan, crystal_pan, sea_evaporator, sea_distiller,
                                         ro_unit, brine_reactor, bromine_stripper, lithium_column)}
BLOCKS = {name: name for name in RIGS}
CELLS = "shape"
