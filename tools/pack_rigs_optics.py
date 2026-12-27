"""Optics and lasers: the glass shop, three lasers, their mirrors and the beam benches.

Every front is to the north: a laser fires out of it, and a mirror or splitter sends the beam that way."""
from pack_rig_kit import box, drum, group, rig
from pack_rigs_works import RUN

COLOUR = {"gas": "brass", "crystal": "red", "diode": "violet"}


def mirror(band, plate="bright"):
    """A post on a foot with a plate that leans toward where the light leaves."""
    def make():
        still = [box(3, 0, 3, 13, 2, 13, "graphite"), box(7, 2, 8, 9, 5, 10, "steel"),
                 box(3, 5, 6, 13, 14, 8, plate, turn=("y", 20, (8, 0, 7))),
                 box(2, 4, 7, 4, 15, 9, COLOUR[band]), box(12, 4, 7, 14, 15, 9, COLOUR[band]),
                 box(7, 14.5, 1, 9, 15.5, 6, COLOUR[band])]
        return rig((1, 1, 1), group(still))
    return make


def laser(band, deep):
    """A sealed tube on saddles with its aperture in the front face."""
    def make():
        end = 16 * deep
        still = [box(1, 0, 1, 15, 3, end - 1, "graphite"), drum("z", (8, 9, 0), 5, (2, end - 2), COLOUR[band], "graphite", sides=14),
                 *[box(2, 3, z, 14, 6, z + 3, "steel_rivet") for z in range(4, end - 4, 14)],
                 box(5, 6, 0, 11, 12, 2, "cast_rivet")]
        glow = [box(7, 8, -.2, 9, 10, 0, "hot", glow=True), box(7, 14, 4, 9, 14.6, end - 4, "cyan", glow=True)]
        return rig((1, 1, deep), group(still), group(glow, when=RUN))
    return make


def bench(head, tex="steel"):
    """A work table with whatever stands over it."""
    def make():
        still = [box(1, 8, 1, 15, 10, 15, tex), *[box(x, 0, z, x + 2, 8, z + 2, "graphite") for x in (1, 13) for z in (1, 13)], *head]
        return rig((1, 1, 1), group(still), group([box(7, 10, 7, 9, 10.6, 9, "hot", glow=True)], when=RUN))
    return make


def arm(tex):
    return [box(2, 10, 12, 4, 16, 14, "cast"), box(2, 14, 6, 10, 16, 14, "cast"), drum("y", (8, 0, 8), 1.5, (11, 14), tex, sides=8)]


def lehr():
    """A long brick tunnel where glass cools a degree at a time."""
    still = [box(1, 0, 2, 47, 8, 30, "brick"), box(3, 8, 4, 45, 22, 28, "brick", up="stone"), box(.5, 9, 9, 3, 18, 23, "cast_rivet"),
             box(45, 9, 9, 47.5, 18, 23, "cast_rivet"), box(8, 22, 14, 12, 30, 18, "cast")]
    glow = [box(10 + 10 * k, 12, 3.6, 16 + 10 * k, 16, 4, "hot" if k < 2 else "ember", glow=True) for k in range(3)]
    return rig((3, 2, 2), group(still), group(glow, when=RUN))


def pad():
    return rig((1, 1, 1), group([box(0, 0, 0, 16, 5, 16, "stone"), box(2, 5, 2, 14, 8, 14, "graphite"),
                                 box(0, 8, 0, 16, 16, 16, "stone", up="steel_rivet")]))


def chamber():
    still = [box(1, 0, 1, 15, 4, 15, "graphite"), drum("y", (8, 0, 8), 6.5, (4, 15), "steel_rivet", "cast", sides=16),
             box(6, 7, .8, 10, 11, 1.8, "cyan")]
    return rig((1, 1, 1), group(still), group([box(6.5, 7.5, .6, 9.5, 10.5, .8, "violet", glow=True)], when=RUN))


RIGS = {
    "annealing_lehr": lehr,
    "lens_grinder": bench([drum("y", (8, 0, 8), 4.5, (10, 12), "stone", sides=14), *arm("bright")]),
    "lens_polisher": bench([drum("y", (8, 0, 8), 4.5, (10, 11.5), "canvas", sides=14), *arm("ceramic")]),
    "coating_chamber": chamber,
    "interferometer": bench([box(2, 10, 2, 6, 15, 6, "cast_rivet"), box(10, 10, 2, 14, 14, 4, "bright"), box(12, 10, 11, 14, 15, 14, "screen")], "stone"),
    "laser_cutter": bench([box(2, 10, 3, 14, 11, 13, "graphite"), *arm("brass")]),
    "laser_welder": bench([box(3, 10, 4, 7, 12, 12, "copper"), box(9, 10, 4, 13, 12, 12, "copper"), *arm("red")]),
    "laser_marker": bench([box(4, 10, 4, 12, 11, 12, "board"), *arm("violet")]),
    "gas_laser": laser("gas", 3),
    "crystal_laser": laser("crystal", 2),
    "diode_laser": laser("diode", 1),
    **{f"mirror_{b}": mirror(b) for b in COLOUR},
    **{f"splitter_{b}": mirror(b, "cyan") for b in COLOUR},
    "isolation_pad": pad,
}
BLOCKS = {name: name for name in RIGS}
