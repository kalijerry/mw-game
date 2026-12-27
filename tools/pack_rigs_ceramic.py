"""Stations of the ceramic plant: powder furnaces, ball mills, forming presses, debinding and sintering kilns and
diamond grinders. One block is about a metre."""
from pack_rig_kit import box, drum, group, slide, spin, curve
from pack_rigs_additive import blender, glovebox, made, press, recovery, sieve, tomograph
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]


def kiln(w, h, d, trim):
    def build():
        """A tunnel kiln segment: an insulated box with a glowing slot and a chimney."""
        x, z = w * 16, d * 16
        solids = [box(4, 4, 6, x - 4, h * 16 - 14, z - 6, "white"), box(4, h * 16 - 14, 6, x - 4, h * 16 - 10, z - 6, trim),
                  drum("y", (x - 14, 0, z // 2), 4, (h * 16 - 10, h * 16 - 1), "graphite", sides=10), *console(8, 8, z - 4)]
        return made((w, h, d), solids, group([box(x // 2 - 8, 16, 5, x // 2 + 8, 22, 6, "hot", glow=True)], when=RUN),
                    group([box(x // 2 - 8, 16, 5, x // 2 + 8, 22, 6, "graphite")], when=STILL))
    return build


def grinder(metal):
    def build():
        """A diamond grinding bench: a wheel on a spindle over a work table. 3 x 3 x 3."""
        solids = [box(6, 4, 10, 42, 18, 38, "gray"), box(10, 18, 16, 38, 20, 32, metal), box(20, 20, 30, 28, 40, 36, "steel"), *console(8, 8, 42)]
        wheel = [drum("x", (0, 30, 24), 8, (21, 27), "bright", sides=14), box(20, 29, 23, 28, 31, 25, "graphite")]
        return made((3, 3, 3), solids, group(wheel, spin("x", (0, 30, 24), 1), when=RUN), group(wheel, when=STILL))
    return build


def caster():
    """A tape casting bed: a slurry hopper, a long belt and a drying hood. 5 x 3 x 2."""
    solids = [box(4, 4, 6, 76, 14, 26, "gray"), box(6, 14, 8, 74, 15, 24, "white"), box(8, 15, 10, 18, 30, 22, "steel"),
              box(40, 24, 6, 72, 34, 26, "bright"), box(40, 14, 6, 42, 24, 8, "steel"), box(70, 14, 24, 72, 24, 26, "steel")]
    sheet = [box(18, 15, 11, 24, 15.6, 21, "hazard")]
    return made((5, 3, 2), solids, group(sheet, slide((1, 0, 0), curve(4, [(0, 0), (4, 44)])), when=RUN), group(sheet, when=STILL))


MAKERS = {"cer_nitrider": kiln(3, 4, 3, "copper"), "cer_carbide_furnace": kiln(4, 4, 3, "graphite"),
          "cer_zirconia_reactor": recovery("white"), "cer_mill_sin": blender, "cer_mill_sic": sieve("steel"),
          "cer_mill_zr": sieve("white"), "cer_press_iso": press(4, 5, 4, "bright"), "cer_press_dry": press(3, 4, 3, "copper"),
          "cer_caster": caster, "cer_debind_ball": kiln(5, 3, 3, "bright"), "cer_debind_ball_fast": kiln(5, 3, 3, "copper"),
          "cer_debind_ring": kiln(4, 3, 3, "bright"), "cer_debind_sheet": kiln(4, 3, 3, "white"),
          "cer_sinter_gas": kiln(5, 4, 3, "copper"), "cer_sinter_hot": press(4, 4, 4, "soot"),
          "cer_sinter_ring": kiln(5, 4, 3, "graphite"), "cer_sinter_sheet": kiln(5, 4, 3, "white"),
          "cer_diamond_press": press(4, 5, 4, "graphite"), "cer_grind_ball": grinder("copper"),
          "cer_grind_ball_lean": grinder("soot"), "cer_grind_ring": grinder("bright"), "cer_grind_insert": grinder("white"),
          "cer_crusher": recovery("copper"), "cer_remill_sic": sieve("copper"), "cer_remill_zr": sieve("soot"),
          "cer_sinter_ring_gas": kiln(5, 4, 3, "copper"), "cer_dust_hood": glovebox}
RIGS = dict(MAKERS)
BLOCKS = {name: name for name in MAKERS}
CELLS = "shape"
