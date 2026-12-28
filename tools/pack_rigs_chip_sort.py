"""Binning stations of the wafer plant: the burn-in oven and the chip sorter. One block to the metre."""
from pack_rig_kit import box, curve, drum, group, lamp, rig, slide, spin
from pack_rigs_chip import RUN, cabinet


def burn_in_oven():
    """A tall heated cabinet: racks of parts glow behind three windows while a fan turns on top. 4 x 4 x 3."""
    solids = [
        *cabinet(0, 0, 10, 64, 12, 48), box(2, 12, 12, 62, 56, 46, "white"), box(4, 56, 14, 60, 60, 44, "graphite"),
        *[box(6 + 19 * k, 22, 11.4, 20 + 19 * k, 46, 12, "screen", glow=True) for k in range(3)],
        *[box(6 + 19 * k, y, 11, 20 + 19 * k, y + 1, 11.4, "steel") for k in range(3) for y in (26, 34, 42)],
        box(2, 49, 11.6, 62, 51, 12, "lamp_amber", glow=True),
    ]
    heat = group([box(6 + 19 * k, 22, 11.2, 20 + 19 * k, 24, 11.4, "hot", glow=True) for k in range(3)], when=RUN)
    fan = group([box(22, 60.2, 28, 42, 61, 30, "bright"), box(31, 60.2, 19, 33, 61, 39, "bright")], spin("y", (32, 60, 29), 3), when=RUN)
    return rig((4, 4, 3), group(solids), heat, fan, lamp(56, 60, 20))


def chip_sorter():
    """A pick head shuttles parts from one tray into three bins. 4 x 3 x 3."""
    solids = [
        *cabinet(0, 0, 8, 64, 16, 48), box(4, 16, 30, 60, 18, 44, "graphite"),
        *[box(6 + 19 * k, 16, 10, 20 + 19 * k, 22, 26, tone) for k, tone in enumerate(("copper", "steel", "gray"))],
        box(2, 16, 44, 6, 40, 47, "steel"), box(58, 16, 44, 62, 40, 47, "steel"), box(2, 36, 36, 62, 40, 44, "white"),
    ]
    head = group([box(10, 28, 30, 18, 36, 40, "white"), drum("y", (14, 0, 35), 1, (22, 28), "bright", sides=8)],
                 slide((1, 0, 0), curve(3, [(0, 0), (.6, 0), (1.2, 19), (1.8, 19), (2.4, 38), (3, 0)], ease=True)), when=RUN)
    rest = group([box(30, 22, 32, 36, 24, 40, "graphite")])
    return rig((4, 3, 3), group(solids), rest, head, lamp(56, 40, 40))


def mask_cleaner():
    """A spin-rinse bowl under a clear hood with a mask carousel beside it. 3 x 3 x 3."""
    solids = [
        *cabinet(0, 0, 8, 48, 18, 48), drum("y", (24, 0, 28), 16, (18, 22), "steel", sides=28),
        box(6, 40, 40, 42, 44, 46, "white"), box(8, 18, 42, 11, 40, 45, "bright"), box(37, 18, 42, 40, 40, 45, "bright"),
        box(8, 41, 39.6, 40, 43, 40, "cyan", glow=True),
    ]
    plate = group([drum("y", (24, 0, 28), 11, (22, 23), "graphite", sides=20), box(18, 23, 22, 30, 24, 34, "bright")], spin("y", (24, 23, 28), 8), when=RUN)
    rest = group([box(34, 18, 12, 44, 24, 18, "graphite")])
    return rig((3, 3, 3), group(solids), rest, plate, lamp(42, 44, 42))


def wafer_gauge():
    """A granite stage under a bridge; a camera head sweeps across the wafer. 3 x 3 x 3."""
    solids = [
        *cabinet(0, 0, 8, 48, 14, 48), box(6, 14, 14, 42, 18, 44, "graphite"), drum("y", (24, 0, 29), 12, (18, 19), "cyan", sides=24),
        box(4, 14, 40, 8, 40, 44, "steel"), box(40, 14, 40, 44, 40, 44, "steel"), box(4, 36, 38, 44, 42, 46, "white"),
    ]
    head = group([box(8, 28, 26, 16, 36, 38, "white"), drum("y", (12, 0, 31), 2, (22, 28), "screen", sides=10)],
                 slide((1, 0, 0), curve(2.4, [(0, 0), (1.2, 22), (2.4, 0)], ease=True)), when=RUN)
    rest = group([box(34, 14, 10, 44, 20, 16, "graphite")])
    return rig((3, 3, 3), group(solids), rest, head, lamp(42, 42, 42))


def trim_etcher():
    """A round vacuum chamber with a glowing port and a gas cabinet. 3 x 3 x 3."""
    solids = [
        *cabinet(0, 0, 8, 48, 14, 48), drum("y", (20, 0, 28), 15, (14, 34), "steel", sides=28),
        drum("y", (20, 0, 28), 10, (34, 40), "white", sides=24), box(36, 14, 30, 46, 44, 46, "graphite"),
        box(15, 20, 12.6, 25, 28, 13.4, "violet", glow=True),
    ]
    plasma = group([box(16, 21, 12, 24, 27, 12.6, "lamp_amber", glow=True)], when=RUN)
    rest = group([box(38, 44, 34, 44, 46, 42, "bright")])
    return rig((3, 3, 3), group(solids), rest, plasma, lamp(42, 46, 44))


def resist_stripper():
    """A wet bench: two heated baths and a basket that dips between them. 4 x 3 x 2."""
    solids = [
        *cabinet(0, 0, 4, 64, 14, 30), box(6, 14, 8, 28, 22, 26, "steel"), box(36, 14, 8, 58, 22, 26, "steel"),
        box(8, 22, 10, 26, 22.4, 24, "violet"), box(38, 22, 10, 56, 22.4, 24, "cyan"), box(2, 14, 26, 62, 44, 30, "white"),
    ]
    basket = group([box(12, 30, 12, 22, 36, 22, "bright")],
                   slide((0, 1, 0), curve(3, [(0, 0), (.8, -9), (1.8, -9), (2.4, 0), (3, 0)], ease=True)), when=RUN)
    rest = group([box(30, 14, 8, 34, 18, 12, "graphite")])
    return rig((4, 3, 2), group(solids), rest, basket, lamp(56, 44, 26))


def layer_etcher():
    """A low chamber with a loading slot and a row of windows. 3 x 3 x 2."""
    solids = [
        *cabinet(0, 0, 4, 48, 14, 30), box(4, 14, 8, 44, 30, 28, "steel"),
        *[box(8 + 12 * k, 18, 7.4, 17 + 12 * k, 26, 8, "screen", glow=True) for k in range(3)],
        box(10, 30, 12, 38, 34, 24, "white"),
    ]
    glow = group([box(8 + 12 * k, 18, 7.2, 17 + 12 * k, 20, 7.4, "violet", glow=True) for k in range(3)], when=RUN)
    rest = group([box(36, 34, 20, 44, 40, 26, "bright")])
    return rig((3, 3, 2), group(solids), rest, glow, lamp(42, 30, 26))


def carrier_bonder():
    """A tape feeder runs past a placement head. 4 x 3 x 2."""
    solids = [
        *cabinet(0, 0, 4, 64, 14, 30), box(2, 14, 12, 62, 16, 22, "graphite"),
        drum("x", (0, 24, 17), 8, (2, 6), "lamp_amber", sides=16), drum("x", (0, 24, 17), 8, (58, 62), "gray", sides=16),
        box(20, 30, 24, 44, 40, 30, "white"), box(20, 14, 24, 24, 30, 28, "steel"), box(40, 14, 24, 44, 30, 28, "steel"),
    ]
    head = group([box(28, 24, 14, 36, 30, 22, "white"), box(30, 18, 16, 34, 24, 20, "bright")],
                 slide((0, 1, 0), curve(1.2, [(0, 0), (.4, -2), (.8, 0), (1.2, 0)], ease=True)), when=RUN)
    rest = group([box(52, 14, 6, 60, 20, 10, "graphite")])
    return rig((4, 3, 2), group(solids), rest, head, lamp(56, 40, 26))


RIGS = {"carrier_bonder": carrier_bonder, "layer_etcher": layer_etcher, "wafer_gauge": wafer_gauge, "trim_etcher": trim_etcher, "resist_stripper": resist_stripper, "mask_cleaner": mask_cleaner, "burn_in_oven": burn_in_oven, "chip_sorter": chip_sorter}
BLOCKS = {"carrier_bonder_t6": "carrier_bonder", "carrier_bonder_t7": "carrier_bonder", "layer_etcher_t5": "layer_etcher", "wafer_gauge_t5": "wafer_gauge", "trim_etcher_t5": "trim_etcher", "resist_stripper_t5": "resist_stripper", "mask_cleaner_t5": "mask_cleaner", "burn_in_oven_t5": "burn_in_oven", "chip_sorter_t5": "chip_sorter"}
CELLS = "shape"
