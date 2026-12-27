"""The beam line, one block each: ion sources, vacuum pipe, accelerating cavity, magnets, junction and the four
end stations. All are a single cell so a line can be laid cell by cell."""

from pack_rig_kit import box, group, lamp, rig


def station(body):
    """A one-block cabinet on a plinth with `body` on it and the usual status lamp."""
    plinth = box(1, 0, 1, 15, 3, 15, "graphite")
    return rig((1, 1, 1), group([plinth] + body), *lamp(14, 12, 14))


def line(extra):
    """A piece of the line: a tube running through at waist height on two feet, plus `extra`."""
    feet = [box(x, 0, 6, x + 2, 6, 10, "steel") for x in (2, 12)]
    tube = [box(0, 6, 6, 16, 10, 10, "bright")]
    return rig((1, 1, 1), group(feet + tube + extra))


def source(colour):
    return lambda: station([box(3, 3, 3, 13, 12, 13, "white"), box(5, 12, 5, 11, 14, 11, colour), box(0, 6, 6, 3, 10, 10, "bright")])


RIGS = {
    "beam_source_proton": source("lamp_amber"),
    "beam_source_electron": source("cyan"),
    "beam_pipe": lambda: line([]),
    "beam_cavity": lambda: line([box(3, 3, 3, 13, 13, 13, "steel_rivet"), box(6, 13, 6, 10, 15, 10, "lamp_amber")]),
    "beam_quad": lambda: line([box(5, 3, 3, 11, 13, 13, "graphite"), box(6, 13, 6, 10, 14, 10, "cyan")]),
    "beam_bend_t1": lambda: line([box(2, 4, 2, 14, 12, 14, "gray")]),
    "beam_bend_t2": lambda: line([box(2, 3, 2, 14, 13, 14, "white"), box(5, 13, 5, 11, 15, 11, "cyan")]),
    "beam_junction": lambda: line([box(4, 4, 4, 12, 12, 12, "steel_rivet"), box(6, 6, 0, 10, 10, 16, "bright")]),
    "beam_implanter": lambda: station([box(2, 3, 2, 14, 12, 14, "white"), box(4, 12, 4, 12, 13, 12, "screen")]),
    "beam_lithography": lambda: station([box(2, 3, 2, 14, 10, 14, "graphite"), box(5, 10, 5, 11, 14, 11, "cyan")]),
    "beam_isotope": lambda: station([box(2, 3, 2, 14, 13, 14, "steel_rivet"), box(6, 13, 6, 10, 14, 10, "lamp_amber")]),
    "beam_radiography": lambda: station([box(3, 3, 2, 13, 13, 6, "white"), box(3, 3, 10, 13, 13, 14, "screen")]),
}
BLOCKS = {k: k for k in RIGS}
CELLS = "shape"
