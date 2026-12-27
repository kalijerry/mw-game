"""The antimatter target, the two magnetic traps and the transport dock, one block each."""

from pack_rig_kit import box, group, lamp, rig


def cabinet(body):
    """A one-block cabinet on a plinth with `body` on it and the usual status lamp."""
    plinth = box(1, 0, 1, 15, 3, 15, "graphite")
    return rig((1, 1, 1), group([plinth] + body), *lamp(14, 12, 14))


RIGS = {
    "antimatter_target": lambda: cabinet([box(2, 3, 2, 14, 13, 14, "steel_rivet"), box(5, 5, 0, 11, 11, 2, "lamp_amber")]),
    "antimatter_trap_small": lambda: cabinet([box(4, 3, 4, 12, 11, 12, "white"), box(3, 6, 3, 13, 8, 13, "cyan")]),
    "antimatter_trap_large": lambda: cabinet([box(2, 3, 2, 14, 13, 14, "white"), box(1, 5, 1, 15, 7, 15, "cyan"), box(1, 9, 1, 15, 11, 15, "cyan")]),
    "antimatter_dock": lambda: cabinet([box(2, 3, 2, 14, 6, 14, "steel_rivet"), box(5, 6, 5, 11, 13, 11, "cyan"), box(6, 13, 6, 10, 15, 10, "lamp_amber")]),
}
BLOCKS = {k: k for k in RIGS}
CELLS = "shape"
