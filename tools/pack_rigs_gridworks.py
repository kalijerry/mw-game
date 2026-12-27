"""Stations of the grid hardware works: clay mill, scrap mill, porcelain press, drying and firing kilns, glazer and
high voltage test bench. One block is about a metre."""
from pack_rig_kit import box, drum, group, slide, curve
from pack_rigs_additive import blender, made, press, recovery, sieve
from pack_rigs_ceramic import kiln
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]


def glazer():
    """A glazing tank with a dipping rack over it. 3 x 3 x 3."""
    solids = [box(6, 4, 8, 42, 20, 40, "gray"), box(8, 18, 10, 40, 21, 38, "copper"), box(6, 4, 22, 9, 44, 26, "steel"),
              box(39, 4, 22, 42, 44, 26, "steel"), box(6, 42, 22, 42, 45, 26, "steel"), *console(8, 8, 42)]
    rack = [box(14, 30, 16, 34, 34, 32, "white"), drum("y", (24, 0, 24), 2, (34, 42), "steel", sides=8)]
    return made((3, 3, 3), solids, group(rack, slide((0, -1, 0), curve(4, [(0, 0), (2, 8), (4, 0)])), when=RUN),
                group(rack, when=STILL))


def hipot():
    """A test bench: two porcelain pieces between electrodes, with a spark while testing. 4 x 3 x 2."""
    solids = [box(4, 4, 6, 60, 16, 26, "gray"), drum("y", (16, 0, 16), 6, (16, 36), "white", sides=12),
              drum("y", (48, 0, 16), 6, (16, 36), "white", sides=12), box(14, 36, 14, 18, 44, 18, "copper"),
              box(46, 36, 14, 50, 44, 18, "copper"), *console(8, 8, 28)]
    return made((4, 3, 2), solids, group([box(18, 42, 15, 46, 43, 17, "hot", glow=True)], when=RUN),
                group([box(18, 42, 15, 46, 43, 17, "graphite")], when=STILL))


MAKERS = {"porcelain_mill_t4": blender, "porcelain_crusher_t4": recovery("steel"),
          "porcelain_press_t4": press(3, 4, 3, "steel"), "porcelain_dryer_t4": kiln(4, 3, 3, "bright"),
          "porcelain_glazer_t4": glazer, "porcelain_kiln_t4": kiln(5, 4, 3, "copper"), "hipot_bench_t4": hipot,
          "xfmr_oil_purifier_t4": recovery("copper"), "xfmr_oil_filter_t4": sieve("copper"),
          "xfmr_tank_welder_t4": press(4, 3, 3, "gray"), "xfmr_stacker_t4": press(3, 4, 3, "white"),
          "xfmr_dryer_t4": kiln(5, 4, 3, "white"), "xfmr_filler_t4": recovery("bright"), "xfmr_test_bench_t4": hipot}
RIGS = dict(MAKERS)
BLOCKS = {name: name for name in MAKERS}
CELLS = "shape"
