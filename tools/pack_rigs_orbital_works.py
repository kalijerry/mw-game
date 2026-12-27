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


def heat_chamber():
    """An upright insulated oven with coolant loops and a viewing port. 4 x 4 x 4."""
    solids = [box(8, 4, 12, 56, 8, 56, "gray"), drum("y", (32, 0, 34), 20, (8, 54), "white", "steel_rivet", sides=18),
              drum("y", (32, 0, 34), 16, (54, 60), "cast_rivet", sides=16),
              *[drum("y", (x, 0, 10), 3, (4, 48), "copper", sides=8) for x in (10, 18)], *console(44, 40, 58)]
    port = [box(26, 28, 13, 38, 40, 14, "lamp_amber", glow=True)]
    return made((4, 4, 4), solids, group(port, when=RUN))


def fit_bay():
    """A cradle holding an open hull section, with a sliding rail that feeds racks in. 5 x 3 x 3."""
    solids = [box(4, 4, 8, 76, 10, 40, "gray"), drum("x", (0, 24, 24), 14, (20, 52), "white", "steel_rivet", sides=16),
              box(52, 20, 18, 74, 23, 30, "steel"), box(62, 23, 18, 72, 38, 30, "green"), *console(4, 26, 40)]
    arm = [box(54, 38, 22, 58, 44, 26, "brass"), box(34, 42, 22, 58, 44, 26, "brass")]
    return made((5, 3, 3), solids, group(arm, when=RUN), group(arm, when=STILL))


def system_bench():
    """A test stand: a module under a frame of cables, with a board of indicator lamps. 5 x 4 x 4."""
    solids = [box(4, 4, 8, 76, 10, 56, "gray"), drum("x", (0, 28, 32), 16, (12, 52), "white", "steel_rivet", sides=18),
              *[box(x, 10, z, x + 4, 60, z + 4, "steel") for x in (8, 56) for z in (12, 48)],
              box(8, 56, 30, 60, 60, 34, "steel"), box(62, 20, 14, 74, 52, 20, "board"), *console(62, 30, 40)]
    lamps = [box(65, y, 13.4, 71, y + 4, 14, "lamp_amber", glow=True) for y in (26, 36, 46)]
    return made((5, 4, 4), solids, group(lamps, when=RUN))


def haul_dock():
    """A charging pad with a flat carrier robot and a stack of kit trays. 4 x 2 x 3."""
    solids = [box(4, 4, 8, 60, 8, 40, "gray"), *[box(40, 8 + i * 6, 14, 56, 12 + i * 6, 34, "brass") for i in range(3)],
              box(8, 8, 36, 14, 30, 40, "steel"), *console(44, 20, 36)]
    cart = [box(12, 10, 16, 32, 18, 32, "white"), box(18, 18, 20, 26, 22, 28, "cyan", glow=True)]
    return made((4, 2, 3), solids, group(cart, when=RUN), group(cart, when=STILL))


def wire_dock():
    """A thin mast arm feeding cable from a drum into a hull section. 4 x 3 x 3."""
    solids = [box(4, 4, 8, 60, 8, 40, "gray"), drum("x", (0, 22, 24), 12, (28, 58), "white", "steel_rivet", sides=16),
              drum("z", (12, 16, 0), 8, (20, 30), "copper", sides=12), box(8, 8, 32, 14, 46, 38, "steel"),
              *console(4, 24, 36)]
    arm = [box(14, 40, 32, 40, 44, 36, "steel"), box(38, 34, 22, 40, 44, 34, "brass")]
    return made((4, 3, 3), solids, group(arm, when=RUN), group(arm, when=STILL))


def tool_rack():
    """A slim rack of battery packs with charge lamps and a tool head on top. 1 x 2 x 1."""
    solids = [box(2, 0, 2, 14, 3, 14, "gray"), *[box(x, 3, 11, x + 2, 28, 13, "steel") for x in (2, 12)],
              *[box(4, y, 4, 12, y + 6, 12, "green") for y in (6, 15)], box(2, 24, 10, 14, 26, 14, "steel"),
              box(6, 26, 6, 10, 31, 12, "brass")]
    lamps = [box(6, y, 3.4, 10, y + 2, 4, "lamp_amber", glow=True) for y in (8, 17)]
    return made((1, 2, 1), solids, group(lamps))


RIGS = {"stw_ring_welder": ring_welder, "stw_leak_chamber": leak_chamber,
        "stw_heat_chamber": heat_chamber, "stw_fit_bay": fit_bay, "stw_system_bench": system_bench,
        "stw_haul_dock": haul_dock, "stw_wire_dock": wire_dock, "stw_tool_rack": tool_rack}
BLOCKS = {name: name for name in RIGS}
