"""The essence workbench: a bronze-bound bench with a focus crystal turning over a ring, a mould tray and vials.

One block, standing on the ground with its front to the north."""
from pack_rig_kit import box, drum, group, rig, spin

ICONS = True


def essence_workbench():
    """Four legs and a lower shelf, a stone work plate, and the focus that draws essence from the vials."""
    legs = [box(x, 0, z, x + 2, 8, z + 2, "darkwood") for x in (1, 13) for z in (2, 12)]
    still = [*legs, box(2, 2.5, 3, 14, 3.5, 13, "timber"), box(0, 8, 1, 16, 10, 15, "timber"),
             box(0, 8.6, .6, 16, 9.4, 1, "bronze"), box(1.5, 10, 2.5, 9.5, 10.6, 9.5, "stone"),
             # the mould tray and its rail on the working side
             box(10.5, 10, 2.5, 15, 10.8, 8, "bronze"), box(11.5, 10.8, 3.5, 14, 11.6, 7, "graphite"),
             # a back board that carries the vial rack
             box(0, 10, 14, 16, 16, 15, "darkwood"), box(1, 12, 12.5, 9, 12.6, 14, "bronze")]
    for x in (2, 4.6, 7.2):
        still += [box(x, 12.6, 12.6, x + 1.4, 14.6, 13.8, "water"), box(x + .3, 14.6, 12.9, x + 1.1, 15.4, 13.5, "bronze")]
    at = (5.5, 0, 6)
    ring = drum("y", at, 3.2, (10.6, 11.2), "bronze", hollow=2.4, sides=12)
    crystal = [box(4.7, 12, 5.2, 6.3, 14.4, 6.8, "lamp_amber", turn=("y", 45, (5.5, 13.2, 6)), glow=True)]
    return rig((1, 1, 1), group([*still, ring]), group(crystal, spin("y", at, 4200), always=True))


RIGS = {"essence_workbench": essence_workbench}
BLOCKS = {"essence_workbench": "essence_workbench"}
