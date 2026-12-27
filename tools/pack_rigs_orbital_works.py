"""Ground assembly of station modules: the ring welder turning a hull section, and the pressure chamber
that a welded shell is sealed in. One block is about a metre."""
from pack_rig_kit import box, drum, group, spin
from pack_rigs_chip import RUN, console
from pack_rigs_composite import STILL, made


def ring_welder():
    """A hull ring on two rollers, turning under a torch on a gantry. 5 x 4 x 3."""
    solids = [box(6, 4, 8, 72, 12, 40, "gray"), *[drum("x", (0, 14, z), 4, (16, 60), "steel_rivet", sides=10) for z in (14, 34)],
              box(8, 12, 21, 12, 56, 27, "steel"), box(8, 52, 21, 46, 56, 27, "lamp_amber"), *console(56, 30, 40)]
    ring = [drum("x", (0, 34, 24), 17, (20, 56), "white", "steel_rivet", sides=18), box(20, 49, 22, 56, 52, 26, "steel")]
    torch = [box(36, 52, 22, 40, 54, 26, "copper"), box(37, 51, 23, 39, 52, 25, "cyan", glow=True)]
    return made((5, 4, 3), solids, group(ring, spin("x", (0, 34, 24), 8), when=RUN), group(ring, when=STILL),
                group(torch, when=RUN))


def leak_chamber():
    """A thick horizontal vessel with a bolted door, gas bottles behind and a gauge board. 5 x 4 x 4."""
    solids = [*[box(x, 4, 14, x + 6, 16, 52, "gray") for x in (14, 56)],
              drum("x", (0, 36, 32), 22, (10, 64), "steel", "steel_rivet", sides=20),
              drum("x", (0, 36, 32), 23.5, (64, 70), "cast_rivet", sides=20),
              *[drum("y", (x, 0, 58), 4, (4, 40), skin, sides=10) for x, skin in ((20, "green"), (32, "brass"))],
              box(40, 44, 6, 58, 56, 9, "board"), *console(58, 22, 56)]
    lamp = [box(43, 48, 5.4, 47, 52, 6, "lamp_amber", glow=True)]
    return made((5, 4, 4), solids, group(lamp, when=RUN))


RIGS = {"stw_ring_welder": ring_welder, "stw_leak_chamber": leak_chamber}
BLOCKS = {name: name for name in RIGS}
