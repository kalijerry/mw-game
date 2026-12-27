"""Stations of the welding plant: edge mills, electrode press and oven, preheat and heat-treatment furnaces,
welding heads for each process, inspection benches and the radiography room. One block is about a metre."""
from pack_rig_kit import box, curve, drum, group, slide, sparks, spin
from pack_rigs_chip import RUN, console
from pack_rigs_composite import STILL, made


def moving(solids, axis, far, period):
    """A part that travels to `far` and back while the machine runs."""
    path = slide(axis, curve(period, [(0, 0), (period / 2, far), (period, 0)]))
    return [group(solids, path, when=RUN), group(solids, when=STILL)]


def mill():
    """A long bed with a milling head running along the plate edge. 6 x 3 x 3."""
    solids = [box(6, 4, 10, 86, 18, 38, "gray"), box(10, 18, 14, 82, 21, 34, "steel"), box(6, 4, 40, 86, 26, 44, "steel_rivet"), *console(40, 30, 40)]
    head = [box(12, 26, 16, 24, 40, 40, "lamp_amber"), drum("y", (18, 0, 22), 4, (21, 28), "bright", sides=10)]
    return made((6, 3, 3), solids, *moving(head, (1, 0, 0), 56, 12))


def shear():
    """A guillotine: a blade drops onto the sheet. 3 x 3 x 3."""
    solids = [box(6, 4, 8, 40, 20, 40, "green"), box(6, 20, 8, 10, 42, 14, "steel"), box(36, 20, 8, 40, 42, 14, "steel"), *console(14, 30, 40)]
    blade = [box(10, 32, 9, 36, 38, 13, "bright")]
    return made((3, 3, 3), solids, *moving(blade, (0, 1, 0), -11, 6))


def pipe_beveler():
    """A chuck spinning against the end of a pipe. 4 x 3 x 3."""
    solids = [box(6, 4, 12, 58, 14, 36, "gray"), drum("x", (0, 26, 24), 7, (6, 36), "bright", "steel", sides=14), box(40, 14, 12, 56, 38, 36, "steel_rivet"), *console(24, 28, 40)]
    cutter = [drum("x", (0, 26, 24), 10, (36, 40), "steel", "hazard", sides=8), box(34, 33, 23, 40, 36, 25, "hot")]
    return made((4, 3, 3), solids, group(cutter, spin("x", (0, 26, 24), 2), when=RUN), group(cutter, when=STILL))


def coater():
    """A press pushing wire through flux paste onto a tray. 4 x 3 x 3."""
    solids = [box(6, 4, 10, 30, 30, 38, "gray"), drum("y", (18, 0, 24), 8, (30, 40), "lamp_amber", sides=12), box(30, 14, 18, 40, 22, 30, "steel"), box(40, 4, 12, 58, 14, 36, "belt"), *console(44, 28, 40)]
    rods = [box(42, 14, z, 54, 16, z + 2, "copper") for z in (15, 20, 25, 30)]
    return made((4, 3, 3), solids, *moving(rods, (1, 0, 0), 4, 4))


def oven(w, h, door, glow):
    def build():
        """A closed furnace with a door that lifts and a glowing mouth."""
        x = w * 16
        solids = [box(6, 4, 8, x - 8, h * 16 - 10, 42, "white"), *[box(a, 4, 7, a + 3, h * 16 - 10, 8, "steel_rivet") for a in (6, x - 11)],
                  box(x // 2 - 4, h * 16 - 10, 20, x // 2 + 4, h * 16 - 2, 28, "vent"), *console(x // 2 - 6, h * 16 - 18, 42)]
        lift = [box(14, 10, 5, x - 16, door, 7, "graphite")]
        return made((w, h, 3), solids, *moving(lift, (0, 1, 0), 6, 16), group([box(16, 10, 7.2, x - 18, 14, 8.2, glow, glow=True)], when=RUN))
    return build


def reel(x, y):
    solids = [drum("z", (x, y, 24), 9, (18, 30), "copper", "steel", sides=16)]
    return [group(solids, spin("z", (x, y, 24), 3), when=RUN), group(solids, when=STILL)]


def drawer():
    """Rod drawn through dies onto a spool. 4 x 3 x 3."""
    solids = [box(6, 4, 14, 58, 16, 34, "gray"), *[box(a, 16, 20, a + 4, 30, 28, "steel") for a in (10, 22)], box(6, 23, 23, 38, 25, 25, "bright"), *console(24, 32, 36)]
    return made((4, 3, 3), solids, *reel(46, 26))


def mixer():
    """A tilted drum blending flux. 3 x 3 x 3."""
    solids = [box(10, 4, 12, 14, 26, 36, "steel"), box(34, 4, 12, 38, 26, 36, "steel"), *console(14, 32, 40)]
    pot = [drum("x", (0, 26, 24), 12, (15, 33), "green", "steel_rivet", sides=14), box(20, 36, 22, 28, 39, 26, "bright")]
    return made((3, 3, 3), solids, group(pot, spin("x", (0, 26, 24), 3), when=RUN), group(pot, when=STILL))


def generator():
    """A small burner under an absorber column and a gas holder. 4 x 4 x 3."""
    solids = [box(6, 4, 12, 24, 20, 36, "graphite"), drum("y", (16, 0, 24), 6, (20, 56), "steel", sides=12), drum("y", (44, 0, 24), 13, (4, 40), "white", sides=18),
              box(16, 46, 23, 44, 49, 25, "copper"), box(43, 40, 23, 45, 49, 25, "copper"), *console(24, 24, 40)]
    return made((4, 4, 3), solids, group([box(9, 8, 10.6, 21, 16, 11.6, "ember", glow=True)], when=RUN))


def welder(w, d, heads, gas, track):
    def build():
        """A welding positioner: joint on a table, torch arm over it, gas bottle behind."""
        x = w * 16
        solids = [box(6, 4, 8, x - 8, 14, d * 16 - 10, "gray"), box(8, 14, 12, x - 10, 18, d * 16 - 14, "steel"), box(10, 18, 20, x - 12, 19, 22, "soot"),
                  box(6, 14, d * 16 - 9, 10, 40, d * 16 - 5, "steel_rivet"), box(6, 36, 20, 10, 40, d * 16 - 5, "steel_rivet"), *console(x - 26, 22, d * 16 - 8)]
        if gas:
            solids += [drum("y", (x - 12, 0, 10), 4, (14, 38), gas, sides=10)]
        arm = [box(12, 30, 19, 16, 40, 23, "lamp_amber"), *[box(13 + 5 * i, 22, 20, 14 + 5 * i, 30, 22, "copper") for i in range(heads)],
               box(12, 36, 19, 16 + 5 * heads, 38, 23, "lamp_amber")]
        arc = [box(13, 19, 20, 15, 22, 22, "cyan", glow=True)]
        travel = slide((1, 0, 0), curve(12, [(0, 0), (6, track), (12, 0)]))
        return made((w, 3, d), solids, group(arm, travel, when=RUN), group(arc, travel, when=RUN), group(arm, when=STILL),
                    *sparks((x // 3, 20, 21), 2, .2, 8, "hot"))
    return build


def bench(lamp_skin):
    def build():
        """An inspection bench with a lamp and a row of checked pieces."""
        solids = [box(6, 4, 10, 42, 18, 38, "gray"), box(8, 18, 12, 40, 20, 36, "white"), *[box(a, 20, 16, a + 6, 23, 32, "steel") for a in (11, 21, 31)],
                  box(6, 18, 36, 10, 40, 38, "steel_rivet"), box(6, 38, 24, 30, 42, 38, "vent"), *console(14, 28, 42)]
        return made((3, 3, 3), solids, group([box(10, 36, 26, 28, 37.6, 34, lamp_skin, glow=True)], when=RUN))
    return build


def scanner():
    """A long rail with an ultrasonic probe walking the seam under a film of water. 6 x 3 x 3."""
    solids = [box(6, 4, 12, 86, 14, 36, "gray"), box(8, 14, 16, 84, 18, 32, "steel"), box(8, 18, 23, 84, 18.6, 25, "water"), box(6, 4, 38, 86, 30, 42, "steel_rivet"), *console(40, 34, 38)]
    probe = [box(12, 26, 18, 20, 32, 40, "lamp_amber"), box(14, 19, 22, 18, 26, 26, "cyan")]
    return made((6, 3, 3), solids, *moving(probe, (1, 0, 0), 62, 16))


def xray_room():
    """A lead-lined booth with a tube head aimed at the pipe and a warning lamp over the door. 5 x 4 x 4."""
    solids = [box(6, 4, 8, 74, 56, 11, "graphite"), box(6, 4, 53, 74, 56, 56, "graphite"), box(6, 4, 11, 9, 56, 53, "graphite"),
              box(9, 4, 11, 70, 10, 53, "gray"), box(9, 52, 11, 70, 56, 53, "graphite"), box(16, 10, 26, 64, 18, 38, "steel"),
              drum("x", (0, 24, 32), 5, (14, 66), "bright", sides=12), box(34, 56, 28, 46, 60, 36, "hazard"), *console(20, 26, 58)]
    tube = [box(34, 36, 26, 46, 52, 38, "white"), drum("y", (40, 0, 32), 3, (31, 36), "gray", sides=10)]
    return made((5, 4, 4), solids, *moving(tube, (1, 0, 0), 14, 16), group([box(36, 60, 30, 44, 62, 34, "red", glow=True)], when=RUN))


def film_room():
    """A lead-lined booth with a film belt round the pipe, a tube on a side arm and a developing tank. 5 x 4 x 4."""
    solids = [box(6, 4, 8, 74, 56, 11, "graphite"), box(6, 4, 53, 74, 56, 56, "graphite"), box(71, 4, 11, 74, 56, 53, "graphite"),
              box(9, 4, 11, 71, 10, 53, "gray"), box(9, 52, 11, 71, 56, 53, "graphite"), box(22, 10, 26, 64, 18, 38, "steel"),
              drum("x", (0, 24, 32), 5, (18, 68), "bright", sides=12), drum("x", (0, 24, 32), 6, (40, 48), "soot", sides=12),
              box(10, 10, 14, 22, 24, 24, "white"), box(11, 23, 15, 21, 24.6, 23, "water"), box(34, 56, 28, 46, 60, 36, "hazard"), *console(20, 26, 58)]
    tube = [box(40, 38, 26, 48, 50, 38, "white"), drum("y", (44, 0, 32), 3, (32, 38), "gray", sides=10)]
    strips = [box(a, 26, 18.5, a + 3, 34, 19.5, "graphite") for a in (11, 15, 19)]
    return made((5, 4, 4), solids, group(tube), *moving(strips, (0, 1, 0), -6, 12), group([box(36, 60, 30, 44, 62, 34, "red", glow=True)], when=RUN))


def screen():
    """A free-standing lead shield on feet. 1 x 3 x 3."""
    solids = [box(5, 4, 4, 11, 44, 44, "graphite"), *[box(4, y, 4, 12, y + 2, 44, "steel_rivet") for y in (14, 30, 42)], box(1, 4, 8, 15, 6, 12, "steel"), box(1, 4, 36, 15, 6, 40, "steel")]
    return made((1, 3, 3), solids)


BLOCKS_AT = {"weld_bevel_mill_t4": mill, "weld_shear_t4": shear, "weld_pipe_beveler_t4": pipe_beveler, "weld_coater_t4": coater,
             "weld_oven_t4": oven(3, 3, 30, "ember"), "weld_wire_drawer_t4": drawer, "weld_flux_mixer_t4": mixer, "weld_co2_t4": generator,
             "weld_stub_t4": oven(3, 4, 34, "hot"), "weld_preheat_t4": oven(5, 3, 26, "ember"), "weld_anneal_t4": oven(6, 4, 40, "hot"),
             "weld_arc_t4": welder(3, 3, 1, None, 14), "weld_arc_cold_t4": welder(3, 2, 1, None, 14), "weld_saw_t4": welder(8, 3, 3, "lamp_amber", 80),
             "weld_mig_t4": welder(4, 3, 1, "green", 30), "weld_tig_t4": welder(4, 3, 2, "cyan", 24), "weld_sample_t4": bench("lamp_amber"),
             "weld_dye_t4": bench("red"), "weld_ut_t4": scanner, "weld_rt_t4": xray_room, "weld_film_t4": film_room, "weld_lead_screen": screen,
             "weld_repair_thick_t4": welder(4, 3, 2, None, 26), "weld_repair_thin_t4": welder(3, 3, 1, "green", 14),
             "weld_repair_pipe_t4": welder(3, 2, 1, "cyan", 14)}
# 别的主题已经用了 weld_saw，埋弧焊机的造型另起名字。
NAMES = {name: name.removesuffix("_t4").replace("weld_saw", "weld_submerged") for name in BLOCKS_AT}
RIGS = {NAMES[name]: make for name, make in BLOCKS_AT.items()}
BLOCKS = dict(NAMES)
CELLS = "shape"
