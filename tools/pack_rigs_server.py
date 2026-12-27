"""Server parts: the board press, the two assembly benches, the cold plate furnace and the mainboard line.

Every front is to the north."""
from pack_rig_kit import box, drum, group, rig
from pack_rigs_works import RUN


def table(head, tex="steel"):
    """A work table with whatever stands over it."""
    def make():
        still = [box(1, 8, 1, 15, 10, 15, tex), *[box(x, 0, z, x + 2, 8, z + 2, "graphite") for x in (1, 13) for z in (1, 13)], *head]
        return rig((1, 1, 1), group(still), group([box(7, 10, 7, 9, 10.6, 9, "hot", glow=True)], when=RUN))
    return make


def gantry(tex):
    """Two posts and a placing head that runs over the work."""
    return [box(1, 10, 12, 3, 16, 14, "cast"), box(13, 10, 12, 15, 16, 14, "cast"), box(1, 14, 12, 15, 16, 14, "cast"),
            box(6, 12, 6, 10, 14, 14, tex)]


def press():
    """Heated platens in a four-column frame."""
    still = [box(1, 0, 1, 15, 4, 15, "graphite"), *[drum("y", (x, 0, z), 1, (4, 14), "bright", sides=8) for x in (3, 13) for z in (3, 13)],
             box(2, 6, 2, 14, 7, 14, "steel_rivet"), box(2, 8, 2, 14, 9, 14, "board"), box(2, 10, 2, 14, 11, 14, "steel_rivet"),
             box(1, 14, 1, 15, 16, 15, "cast_rivet")]
    glow = [box(4, 7.2, 1.6, 12, 7.8, 2, "hot", glow=True)]
    return rig((1, 1, 1), group(still), group(glow, when=RUN))


def furnace():
    """A brick tunnel with a belt mouth at each end."""
    still = [box(1, 0, 1, 15, 4, 15, "graphite"), box(2, 4, 2, 14, 13, 14, "brick", up="stone"), box(0, 6, 5, 2, 10, 11, "cast_rivet"),
             box(14, 6, 5, 16, 10, 11, "cast_rivet"), box(7, 13, 10, 9, 16, 12, "cast")]
    glow = [box(5, 7, 1.6, 11, 10, 2, "ember", glow=True)]
    return rig((1, 1, 1), group(still), group(glow, when=RUN))


RIGS = {
    "board_press": press,
    "dimm_line": table(gantry("board")),
    "psu_bench": table([box(3, 10, 3, 7, 13, 7, "copper"), box(9, 10, 3, 13, 14, 7, "graphite"), *gantry("copper")]),
    "coldplate_furnace": furnace,
    "mainboard_line": table([box(3, 10, 2, 13, 10.6, 10, "board"), *gantry("bright")], "cast"),
}
BLOCKS = {name: name for name in RIGS}
