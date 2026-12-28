"""The hydrothermal autoclave of the crystal line. One block is about a metre."""
from pack_rig_kit import box, drum, group
from pack_rigs_additive import made
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]


def autoclave():
    """A tall thick-walled vessel with a bolted lid and a sight window that glows while growing. 1 x 3 x 1."""
    solids = [drum("y", (8, 0, 9), 6, (4, 36), "steel", sides=14), drum("y", (8, 0, 9), 7, (36, 40), "steel_rivet", sides=14),
              drum("y", (8, 0, 9), 2, (40, 45), "gray", sides=8), *console(1, 8, 4),
              *[drum("y", (8, 0, 9), 6.5, (y, y + 2), "copper", hollow=5.5, sides=14) for y in (12, 26)]]
    return made((1, 3, 1), solids, group([box(6, 18, 2.6, 10, 24, 3.2, "hot", glow=True)], when=RUN),
                group([box(6, 18, 2.6, 10, 24, 3.2, "graphite")], when=STILL))


MAKERS = {"hydro_autoclave_t6": autoclave}
RIGS = dict(MAKERS)
BLOCKS = {name: name for name in MAKERS}
CELLS = "shape"
