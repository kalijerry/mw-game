"""Stations of the additive plant: gas atomisers, powder sieves and the blender, laser powder-bed printers,
hot isostatic presses, tomography cabinets and the inert glovebox. One block is about a metre."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, sparks, spin
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]


def made(size, solids, *moving):
    w, h, d = size
    x, y, z = w * 16, h * 16, d * 16
    base = [box(0, 0, 0, x, 4, z, "graphite"), box(0, 4, 2, x, 4.4, 5, "hazard"), box(x - 3, 4, z - 3, x, y, z, "gray")]
    return rig(size, group(base + solids), *moving, lamp(x - 8, y - 4, z - 6))


def atomiser(metal):
    def build():
        """A tall gas atomising tower: a melt pot on top, the spray chamber below, a cyclone beside it. 4 x 6 x 3."""
        solids = [drum("y", (22, 0, 26), 8, (4, 18), "steel", sides=14), drum("y", (22, 0, 26), 15, (18, 62), "white", sides=20),
                  drum("y", (22, 0, 26), 10, (62, 70), "steel", sides=16), box(10, 70, 14, 34, 88, 38, metal),
                  *[drum("y", (22, 0, 26), 16, (y, y + 2), "steel_rivet", hollow=13, sides=20) for y in (22, 40, 58)],
                  drum("y", (48, 0, 30), 7, (24, 56), "gray", sides=14), box(34, 40, 24, 46, 46, 30, "copper"), *console(44, 18, 6)]
        return made((4, 6, 3), solids, group([box(15, 34, 10, 29, 52, 11.4, "hot", glow=True)], when=RUN),
                    puffs((48, 58, 30), 8, 3, 3, 1.6, "soot", (1, 0)))
    return build


def sieve(metal):
    def build():
        """Three screen decks stacked on springs that shake while running. 3 x 4 x 3."""
        decks = [g for y, r in ((18, 15), (30, 13), (42, 11))
                 for g in (drum("y", (24, 0, 24), r, (y, y + 8), "steel", sides=18),
                           drum("y", (24, 0, 24), r + 1, (y + 8, y + 10), metal, sides=18))]
        solids = [box(8, 4, 8, 40, 12, 40, "gray"), *[drum("y", (x, 0, z), 2, (12, 18), "bright", sides=8) for x in (14, 34) for z in (14, 34)],
                  box(36, 4, 34, 46, 20, 44, "steel")]
        shake = slide((1, 0, 0), curve(.3, [(0, -1), (.15, 1), (.3, -1)]))
        return made((3, 4, 3), solids, group(decks, shake, when=RUN), group(decks, when=STILL))
    return build


def recovery(metal):
    def build():
        """An enclosed reclaim sieve with a magnet bar and two collecting cans. 4 x 3 x 3."""
        solids = [box(10, 18, 12, 40, 38, 36, "gray"), box(14, 38, 16, 36, 46, 32, metal), box(40, 24, 20, 52, 28, 28, "steel"),
                  *[drum("y", (x, 0, 24), 6, (4, 18), "white", sides=12) for x in (18, 34)], *console(46, 30, 6)]
        rotor = [drum("x", (0, 28, 11), 4, (14, 36), "bright", sides=8), box(24, 31, 9, 26, 33, 11, "hazard")]
        return made((4, 3, 3), solids, group(rotor, spin("x", (0, 28, 11), 1), when=RUN), group(rotor, when=STILL))
    return build


def blender():
    """A double-cone drum tumbling old and fresh powder between two posts. 4 x 4 x 3."""
    solids = [*[box(a, 4, 20, a + 6, 34, 28, "lamp_amber") for a in (6, 50)], *console(10, 20, 40)]
    tumbler = [drum("x", (0, 34, 24), 13, (24, 40), "steel", "bright", sides=12), drum("x", (0, 34, 24), 8, (14, 24), "steel", sides=12),
               drum("x", (0, 34, 24), 8, (40, 50), "steel", sides=12), box(30, 46, 22, 34, 49, 26, "hazard")]
    return made((4, 4, 3), solids, group(tumbler, spin("x", (0, 34, 24), 3), when=RUN), group(tumbler, when=STILL))


def printer(w, h, d, metal):
    def build():
        """A powder-bed printer: a closed chamber with a window, a recoater blade and a laser spot."""
        x, z = w * 16, d * 16
        solids = [box(6, 4, 8, x - 8, 20, z - 8, "gray"), box(6, 20, z - 12, x - 8, h * 16 - 10, z - 8, "white"),
                  *[box(a, 20, 8, a + 4, h * 16 - 10, z - 8, "white") for a in (6, x - 12)],
                  box(6, h * 16 - 10, 8, x - 8, h * 16 - 6, z - 8, "graphite"), box(12, 20, 14, x - 14, 22, z - 14, metal),
                  *console(x // 2 - 6, 8, z - 6)]
        blade = [box(10, 22, 12, 13, 27, z - 14, "bright")]
        sweep = slide((1, 0, 0), curve(6, [(0, 0), (3, x - 27), (6, 0)]))
        dot = [box(14, 22, 16, 16, 23.4, 18, "hot", glow=True)]
        scan = slide((1, 0, 0), curve(2, [(0, 0), (1, x - 34), (2, 0)]))
        cross = slide((0, 0, 1), curve(5, [(0, 0), (2.5, z - 34), (5, 0)]))
        return made((w, h, d), solids, group(blade, sweep, when=RUN), group(blade, when=STILL),
                    group(dot, scan, cross, when=RUN), sparks((x // 2, 24, z // 2), .4, .1, 3, count=4, life=.3, up=3))
    return build


def press(w, h, d, metal):
    def build():
        """A thick-walled upright pressure vessel in a yoke frame; its band glows while pressing."""
        x, z = w * 16, d * 16
        cx, cz = x // 2 - 4, z // 2
        r, top = min(x, z) // 2 - 10, h * 16 - 14
        solids = [*[box(a, 4, cz - 4, a + 5, top + 8, cz + 4, "lamp_amber") for a in (cx - r - 6, cx + r + 1)],
                  box(cx - r - 6, top + 2, cz - 4, cx + r + 6, top + 8, cz + 4, "lamp_amber"),
                  drum("y", (cx, 0, cz), r, (6, top - 6), "steel", sides=20), drum("y", (cx, 0, cz), r - 3, (top - 6, top + 2), metal, sides=16),
                  *[drum("y", (cx, 0, cz), r + 1, (y, y + 3), "steel_rivet", hollow=r - 2, sides=20) for y in (12, top - 14)],
                  *console(x - 20, 18, 6)]
        glow = drum("y", (cx, 0, cz), r + .6, (top // 2 - 3, top // 2 + 3), "hot", hollow=r - 1, sides=20, glow=True)
        return made((w, h, d), solids, group([glow], when=RUN))
    return build


def tomograph(w, h, d, metal):
    def build():
        """A shielded cabinet with a window; the part turns between the tube and the detector."""
        x, z = w * 16, d * 16
        cx, cz = x // 2 - 4, z // 2
        solids = [box(6, 4, 8, x - 10, 16, z - 8, "gray"), box(6, 16, z - 12, x - 10, h * 16 - 6, z - 8, "graphite"),
                  box(8, 16, cz - 8, 18, 30, cz + 8, "lamp_amber"), box(x - 22, 16, cz - 10, x - 16, 36, cz + 10, "screen"),
                  drum("y", (cx, 0, cz), 6, (16, 20), "bright", sides=14), *console(x // 2 - 6, 8, z - 6)]
        part = [box(cx - 4, 20, cz - 2, cx + 4, 32, cz + 2, metal)]
        return made((w, h, d), solids, group(part, spin("y", (cx, 0, cz), 4), when=RUN), group(part, when=STILL),
                    group([box(18, 24, cz - .5, x - 22, 25, cz + .5, "cyan", glow=True)], when=RUN))
    return build


def glovebox():
    """A sealed window box on legs with two glove ports and a gas bottle. 3 x 3 x 2."""
    solids = [*[box(a, 4, 6, a + 3, 16, 26, "steel") for a in (4, 32)], box(4, 16, 6, 36, 38, 26, "white"), box(7, 20, 5.4, 33, 35, 6, "screen"),
              *[drum("z", (a, 24, 0), 4, (3, 6), "graphite", sides=10) for a in (13, 27)], drum("y", (42, 0, 18), 4, (4, 34), "green", sides=12)]
    return made((3, 3, 2), solids)


MAKERS = {"am_atomizer_ti": atomiser("white"), "am_atomizer_ni": atomiser("copper"), "am_atomizer_al": atomiser("bright"),
          "am_sieve_ti": sieve("white"), "am_sieve_ni": sieve("copper"), "am_sieve_al": sieve("bright"),
          "am_recover_ni": recovery("copper"), "am_recover_ti": recovery("white"), "am_blender_ni": blender,
          "am_print_blade": printer(5, 4, 3, "copper"), "am_print_blade_aged": printer(5, 4, 3, "soot"),
          "am_print_injector": printer(4, 5, 4, "copper"), "am_print_exchanger": printer(5, 4, 4, "bright"),
          "am_print_exchanger_fast": printer(6, 4, 4, "bright"), "am_print_shell": printer(4, 4, 4, "white"),
          "am_print_shell_fast": printer(5, 4, 4, "white"), "am_print_gear": printer(4, 3, 3, "white"),
          "am_hip_blade": press(5, 6, 4, "copper"), "am_hip_injector": press(4, 5, 4, "copper"),
          "am_hip_exchanger": press(5, 5, 4, "bright"), "am_hip_shell": press(4, 6, 4, "white"),
          "am_scan_blade": tomograph(5, 4, 3, "copper"), "am_scan_injector": tomograph(4, 4, 3, "soot"),
          "am_scan_exchanger": tomograph(5, 3, 4, "bright"), "am_scan_shell": tomograph(4, 3, 3, "white"),
          "am_inert_station": glovebox,
          "am_print_blisk": printer(5, 5, 4, "copper"), "am_hip_blisk": press(5, 6, 4, "soot"),
          "am_scan_blisk": tomograph(5, 4, 4, "copper")}
RIGS = dict(MAKERS)
BLOCKS = {name: name for name in MAKERS}
CELLS = "shape"
