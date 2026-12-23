"""The high-bay warehouse: a pallet rack cell, the stacker crane's mast at the head of the aisle and the warehouse desk.
One block is about a metre. The crane's carriage itself runs along the aisle as cargo does, so the block here is its home."""
from pack_rig_kit import box, group, rig, spin

TONE = "lamp_amber"


def high_rack():
    """One rack cell: four uprights, two beams and a deck to set a pallet on. 1 x 1 x 1 block."""
    posts = [box(x, 0, z, x + 1.5, 16, z + 1.5, "copper") for x in (0, 14.5) for z in (0, 14.5)]
    beams = [box(0, y, z, 16, y + 1.5, z + 1, TONE) for y in (1, 14.5) for z in (0.2, 14.8)]
    deck = [box(1, 2.5, z, 15, 3.2, z + 1.6, "steel") for z in (1.5, 5.2, 9, 12.8)]
    return rig((1, 1, 1), group(posts + beams + deck))


def stacker_crane():
    """Floor rail, buffer stops and the mast the carriage climbs. 1 x 4 x 1 block."""
    solids = [box(0, 0, 0, 16, 2, 16, "graphite"), box(3, 2, 0, 5, 3.5, 16, "steel"), box(11, 2, 0, 13, 3.5, 16, "steel"),
              box(1, 3.5, 1, 15, 6, 3, "hazard"), box(6, 2, 2, 10, 62, 6, TONE), box(2, 52, 1, 14, 64, 13, TONE), box(3, 55, 0.6, 13, 61, 1, "screen", glow=True),
              box(7, 6, 6, 9, 60, 6.6, "steel"), box(10, 6, 2, 14, 18, 8, "white"), box(10.5, 10, 8, 13.5, 15, 8.6, "screen", glow=True)]
    wheel = [box(6, 49, 7, 10, 51, 9, "steel")]
    return rig((1, 4, 1), group(solids), group(wheel, spin("y", (8, 50, 8), 3.0)))


def warehouse_desk():
    """The counter goods are booked in and out over: a slatted bench, a screen and a lamp. 1 x 2 x 1 block."""
    solids = [box(0, 0, 0, 16, 2, 16, "graphite"), box(1, 2, 2, 15, 11, 14, "white"), box(0, 11, 0, 16, 13, 16, "gray"),
              box(2, 13, 6, 14, 24, 14, "white"), box(3, 15, 5.4, 13, 23, 6, "screen", glow=True),
              box(1, 4, 1.4, 7, 9, 2, "vent_white"), box(9, 4, 1.4, 15, 9, 2, "vent_white"),
              box(13, 13, 2, 15, 30, 4, "steel"), box(12, 30, 1, 16, 32, 5, TONE)]
    return rig((1, 2, 1), group(solids))


RIGS = {"high_rack": high_rack, "stacker_crane": stacker_crane, "warehouse_desk": warehouse_desk}
BLOCKS = {f"{k}_t4": k for k in RIGS}
CELLS = "shape"
