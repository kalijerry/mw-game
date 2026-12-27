"""Devices of the isotope shop: target press, core channel, beam target, cooling pool, two hot cells, their
manipulator and the dispensing bench. All stand one block wide and deep so they line up face to face."""
from pack_rig_kit import box, curve, drum, group, slide, swing
from pack_rigs_chip import RUN
from pack_rigs_composite import STILL, made


def moving(solids, axis, far, period):
    """A part that travels to `far` and back while the machine runs."""
    path = slide(axis, curve(period, [(0, 0), (period / 2, far), (period, 0)]))
    return [group(solids, path, when=RUN), group(solids, when=STILL)]


def panel(y):
    """A small screen on the front face."""
    return [box(3, y, 1.2, 10, y + 4, 2, "graphite"), box(3.6, y + .6, .9, 9.4, y + 3.4, 1.3, "screen", glow=True)]


def press():
    """Two columns and a ram that stamps a target capsule on its bed."""
    solids = [box(2, 4, 3, 14, 10, 13, "gray"), box(5, 10, 6, 11, 11, 10, "bright"), box(2, 10, 7, 4, 28, 9, "steel"),
              box(12, 10, 7, 14, 28, 9, "steel"), box(2, 26, 6, 14, 29, 10, "steel_rivet"), *panel(5)]
    ram = [drum("y", (8, 0, 8), 2, (18, 26), "bright", sides=10), box(5, 16, 6, 11, 18, 10, "hazard")]
    return made((1, 2, 1), solids, *moving(ram, (0, 1, 0), -5, 4))


def core_channel():
    """A shielded shaft into the core with a rod that dips and rises over a blue glow."""
    solids = [drum("y", (8, 0, 8), 6.5, (4, 24), "graphite", sides=14), drum("y", (8, 0, 8), 7, (22, 25), "steel_rivet", hollow=4, sides=14),
              box(2, 24, 7, 3.5, 44, 9, "steel"), box(12.5, 24, 7, 14, 44, 9, "steel"), box(2, 42, 7, 14, 45, 9, "hazard"), *panel(10)]
    rod = [drum("y", (8, 0, 8), 1.6, (28, 42), "bright", sides=8), drum("y", (8, 0, 8), 2.4, (26, 29), "copper", sides=8)]
    return made((1, 3, 1), solids, *moving(rod, (0, 1, 0), -6, 16), group([drum("y", (8, 0, 8), 3.6, (24.2, 25.4), "cyan", sides=12, glow=True)], when=RUN))


def beam_target():
    """A beam tube ending on a water-cooled target block."""
    solids = [box(4, 4, 5, 12, 14, 11, "gray"), drum("x", (0, 19, 8), 2.6, (0, 7), "copper", sides=12),
              drum("x", (0, 19, 8), 3.4, (2, 4), "steel_rivet", sides=12), box(7, 14, 4, 13, 24, 12, "steel"),
              box(13, 16, 6, 14, 22, 10, "hazard"), drum("y", (11, 0, 11), .9, (24, 30), "water", sides=6), *panel(8)]
    return made((1, 2, 1), solids, group([box(6.4, 17.6, 6.6, 7.2, 20.4, 9.4, "cyan", glow=True)], when=RUN))


def pool():
    """An open water basin with capsules resting on the floor."""
    solids = [box(1, 4, 1, 15, 14, 3, "steel"), box(1, 4, 13, 15, 14, 15, "steel"), box(1, 4, 3, 3, 14, 13, "steel"),
              box(13, 4, 3, 15, 14, 13, "steel"), box(3, 4, 3, 13, 12, 13, "water"), box(1, 14, 1, 15, 15, 3, "hazard")]
    glow = [box(x, 12.1, 6, x + 1.6, 12.5, 10, "cyan", glow=True) for x in (4.5, 7.2, 9.9)]
    return made((1, 1, 1), solids, group(glow))


def hot_cell(h, wall):
    def build():
        """A shielded box with a thick window and two tongs working behind it."""
        top = h * 16 - 6
        solids = [box(1, 4, 3, 15, 12, 15, "graphite"), box(1, 12, 3, 1 + wall, top, 15, "graphite"),
                  box(15 - wall, 12, 3, 15, top, 15, "graphite"), box(1, 12, 15 - wall, 15, top, 15, "graphite"),
                  box(1, top, 3, 15, top + 3, 15, "steel_rivet"), box(1 + wall, 12, 3, 15 - wall, 13, 15 - wall, "steel"),
                  box(1 + wall, 22, 2.6, 15 - wall, 23, 3.4, "hazard"), box(6.5, 13, 8, 9.5, 17, 11, "lamp_amber"), *panel(5)]
        tongs = [box(x, 18, 6, x + 1, top - 1, 7, "bright") for x in (5.5, 9.5)]
        return made((1, h, 1), solids, *moving(tongs, (0, 1, 0), -3, 8))
    return build


def manipulator():
    """A post with a jointed arm that reaches into the cell beside it."""
    solids = [box(4, 4, 5, 12, 8, 13, "gray"), drum("y", (8, 0, 9), 2, (8, 24), "steel", sides=10), *panel(4)]
    arm = [box(7, 23, 4, 9, 26, 11, "lamp_amber"), box(7.3, 17, 3, 8.7, 24, 4.6, "bright"), box(6.2, 15, 3, 7.2, 17.5, 4.6, "steel"),
           box(8.8, 15, 3, 9.8, 17.5, 4.6, "steel")]
    sway = swing("y", (8, 24, 9), curve(10, [(0, -30), (5, 30), (10, -30)], ease=True))
    return made((1, 2, 1), solids, group(arm, sway, when=RUN), group(arm, when=STILL))


def dispenser():
    """A shielded bench filling small vials under a travelling nozzle."""
    solids = [box(1, 4, 3, 15, 14, 14, "white"), box(1, 14, 3, 15, 15, 14, "steel"), box(1, 15, 12, 15, 28, 14, "graphite"),
              box(1, 26, 8, 15, 28, 12, "steel_rivet"), *[drum("y", (x, 0, 7), 1.2, (15, 19), "lamp_amber", sides=8) for x in (4, 8, 12)], *panel(6)]
    nozzle = [box(3.2, 22, 6.2, 4.8, 26, 7.8, "bright"), box(3, 26, 6, 5, 27, 9, "gray")]
    return made((1, 2, 1), solids, *moving(nozzle, (1, 0, 0), 8, 6))


BLOCKS_AT = {"iso_target_press": press, "iso_core_channel": core_channel, "iso_beam_target": beam_target, "iso_pool": pool,
             "iso_hot_cell": hot_cell(2, 2), "iso_hot_cell_heavy": hot_cell(3, 3.5), "iso_manipulator": manipulator,
             "iso_dispenser": dispenser}
RIGS = dict(BLOCKS_AT)
BLOCKS = {name: name for name in BLOCKS_AT}
CELLS = "shape"
