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


RIGS = {"burn_in_oven": burn_in_oven, "chip_sorter": chip_sorter}
BLOCKS = {"burn_in_oven_t5": "burn_in_oven", "chip_sorter_t5": "chip_sorter"}
CELLS = "shape"
