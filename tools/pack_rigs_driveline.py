"""Stations of the drivetrain assembly works: billet furnace, forging press, tempering line, gear center, gearbox cell,
drive assembly line and run-in test line. One block is about a metre."""
from pack_rig_kit import box, drum, group, slide, spin, curve
from pack_rigs_additive import made, press
from pack_rigs_ceramic import grinder, kiln
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]


def assembly_line():
    """A conveyor under two gantries; a carriage carries the drive unit along it. 6 x 3 x 3."""
    solids = [box(4, 4, 12, 92, 12, 36, "gray"), box(6, 12, 14, 90, 14, 34, "steel"),
              *[box(a, 4, z, a + 4, 40, z + 3, "lamp_amber") for a in (24, 64) for z in (8, 37)],
              *[box(a, 40, 8, a + 4, 43, 40, "lamp_amber") for a in (24, 64)], *console(10, 10, 46)]
    carriage = [box(8, 14, 16, 22, 17, 32, "graphite"), box(10, 17, 19, 20, 27, 29, "copper")]
    return made((6, 3, 3), solids, group(carriage, slide((1, 0, 0), curve(8, [(0, 0), (6, 66), (8, 0)])), when=RUN),
                group(carriage, when=STILL))


def run_in():
    """A back to back test line: a motor drives the unit under test against a load drum. 5 x 3 x 2."""
    solids = [box(4, 4, 5, 76, 14, 27, "gray"), box(8, 14, 8, 24, 30, 24, "steel"), box(56, 14, 7, 74, 34, 25, "copper"),
              box(32, 14, 10, 48, 20, 22, "graphite"), *console(8, 8, 30)]
    shaft = [drum("x", (0, 25, 16), 3, (24, 56), "bright", sides=10), drum("x", (0, 25, 16), 7, (34, 46), "steel", sides=14),
             box(39, 31, 15, 41, 33, 17, "hazard")]
    return made((5, 3, 2), solids, group(shaft, spin("x", (0, 25, 16), 1), when=RUN), group(shaft, when=STILL))


MAKERS = {"dl_billet_furnace_t4": kiln(5, 3, 3, "copper"), "dl_forge_press_t4": press(4, 5, 3, "steel"),
          "dl_temper_line_t4": kiln(6, 3, 3, "gray"), "dl_gear_center_t4": grinder("steel"),
          "dl_box_cell_t4": press(4, 3, 3, "bright"), "dl_drive_line_t4": assembly_line, "dl_run_in_t4": run_in}
RIGS = dict(MAKERS)
BLOCKS = {name: name for name in MAKERS}
CELLS = "shape"
