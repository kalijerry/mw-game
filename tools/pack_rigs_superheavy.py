"""The hot line, one block each: target station, splitter, cold latch, fixer, two transfer tubes and the
block that cools a target. Tubes reach every side, so a run can turn or climb anywhere."""

from pack_rig_kit import box, group, lamp, rig


def cabinet(body):
    """A one-block machine on a plinth, with the usual status lamp."""
    plinth = box(1, 0, 1, 15, 3, 15, "graphite")
    return rig((1, 1, 1), group([plinth] + body), *lamp(14, 12, 14))


def tube(wall, core):
    """A square knot with an arm to every side."""
    arms = [box(0, 6, 6, 16, 10, 10, wall), box(6, 0, 6, 10, 16, 10, wall), box(6, 6, 0, 10, 10, 16, wall)]
    return rig((1, 1, 1), group(arms + [box(5, 5, 5, 11, 11, 11, core)]))


def fins():
    """A stack of plates round a cold core."""
    plates = [box(1, y, 1, 15, y + 1, 15, "bright") for y in range(1, 15, 3)]
    return rig((1, 1, 1), group(plates + [box(4, 0, 4, 12, 16, 12, "cyan")]))


RIGS = {
    "heavy_target_station": lambda: cabinet([box(2, 3, 2, 14, 11, 14, "steel_rivet"), box(4, 11, 4, 12, 14, 12, "lamp_amber"), box(6, 6, 0, 10, 10, 2, "bright")]),
    "nuclide_splitter": lambda: cabinet([box(3, 3, 3, 7, 14, 13, "white"), box(9, 3, 3, 13, 14, 13, "white"), box(7, 5, 5, 9, 12, 11, "cyan")]),
    "nuclide_latch": lambda: cabinet([box(2, 3, 2, 14, 14, 14, "white"), box(4, 5, 1, 12, 12, 2, "cyan")]),
    "nuclide_fixer": lambda: cabinet([box(3, 3, 3, 13, 9, 13, "graphite"), box(5, 9, 5, 11, 14, 11, "screen"), box(2, 5, 6, 14, 7, 10, "bright")]),
    "transfer_tube": lambda: tube("steel", "steel_rivet"),
    "transfer_tube_t7": lambda: tube("bright", "cyan"),
    "target_cooler": fins,
}
BLOCKS = {k: k for k in RIGS}
CELLS = "shape"
