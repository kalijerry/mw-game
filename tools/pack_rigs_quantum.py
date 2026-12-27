"""The quantum tower, one block each: control cabinet, solver cabinet, cooling stage, chip mount and the
panel that keeps stray fields out. Stages and mounts hang under the cabinet, so their rods run the full
height of the block and line up from one to the next."""

from pack_rig_kit import box, drum, group, lamp, rig

RODS = [(3, 3), (13, 3), (3, 13), (13, 13)]


def rods(tex="brass"):
    """Four hanging rods and the thin tube bundle in the middle."""
    posts = [box(x - 0.6, 0, z - 0.6, x + 0.6, 16, z + 0.6, tex) for x, z in RODS]
    return posts + [box(7, 0, 7, 9, 16, 9, "copper")]


def cabinet(*body):
    """A one-block machine with the usual status lamp."""
    return rig((1, 1, 1), group([box(1, 0, 1, 15, 2, 15, "graphite")] + list(body)), *lamp(14, 12, 14))


def general():
    """White racks round a dark screen, with cable trunks on top."""
    racks = [box(2, 2, 2, 14, 13, 14, "white"), box(4, 4, 1, 12, 11, 2, "screen"), box(3, 13, 3, 6, 16, 13, "copper")]
    return cabinet(*racks, box(10, 13, 3, 13, 16, 13, "copper"))


def solver():
    """Shorter and darker, with one trunk."""
    return cabinet(box(2, 2, 2, 14, 10, 14, "graphite"), box(4, 4, 1, 12, 8, 2, "screen"), box(6, 10, 4, 10, 14, 12, "copper"))


def stage():
    """A wide gold-coloured plate over a smaller copper one, with coiled tube between and below."""
    plate = [drum("y", (8, 0, 8), 7.5, (11, 12.5), "brass"), drum("y", (8, 0, 8), 5, (4.5, 5.5), "copper")]
    coil = [drum("y", (8, 0, 8), 3.4, (y, y + 0.7), "bright") for y in (1.5, 7, 9)]
    return rig((1, 1, 1), group(rods() + plate + coil))


def mount():
    """Two chip carriers clamped back to back under a brass flange, each with its chip and four pads."""
    cards = [box(4, 3, 5, 12, 12, 6.4, "violet"), box(4, 3, 9.6, 12, 12, 11, "violet")]
    for z0, z1 in ((4.6, 5), (11, 11.4)):
        cards += [box(6, 5.5, z0, 10, 9.5, z1, "bright")]
        cards += [box(x, y, z0, x + 1.6, y + 1.2, z1, "brass") for x in (4.4, 10) for y in (3.6, 10.2)]
    return rig((1, 1, 1), group(rods() + cards + [drum("y", (8, 0, 8), 6.5, (14, 15.2), "brass")]))


def panel():
    """A plain slab with riveted edges; it is meant to stand in rows."""
    return rig((1, 1, 1), group([box(0, 0, 0, 16, 16, 16, "steel_rivet")]))


RIGS = {
    "quantum_cabinet": general,
    "quantum_annealer": solver,
    "dilution_stage": stage,
    "chip_mount": mount,
    "mu_panel": panel,
}
BLOCKS = {k: k for k in RIGS}
CELLS = "shape"
