"""Stations of the nano-carbon plant and the composite plant: deposition furnaces, acid baths, the spinner,
layup gantries, autoclaves, trimming, ultrasonic inspection and bonding jigs. One block is about a metre."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, sparks, spin
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]


def base(w, h, d):
    """Floor plate, hazard line and a mast at the back right corner that carries the signal lamp."""
    x, y, z = w * 16, h * 16, d * 16
    return [box(0, 0, 0, x, 4, z, "graphite"), box(0, 4, 2, x, 4.4, 5, "hazard"), box(x - 3, 4, z - 3, x, y, z, "gray")]


def made(size, solids, *moving):
    w, h, d = size
    return rig(size, group(base(w, h, d) + solids), *moving, lamp(w * 16 - 8, h * 16 - 4, d * 16 - 6))


def turning(solids, axis, at, period):
    return [group(solids, spin(axis, at, period), when=RUN), group(solids, when=STILL)]


def fluidised_bed():
    """A tall quartz-lined column with a glowing bed and a cyclone catching the soot. 4 x 6 x 3."""
    solids = [drum("y", (22, 0, 26), 16, (4, 70), "white", sides=20), drum("y", (22, 0, 26), 11, (70, 90), "steel", sides=16),
              *[drum("y", (22, 0, 26), 17, (y, y + 2), "steel_rivet", hollow=14, sides=20) for y in (20, 44, 66)],
              drum("y", (48, 0, 30), 8, (36, 72), "gray", sides=14), drum("y", (48, 0, 30), 4, (4, 36), "gray", sides=12),
              drum("x", (0, 80, 26), 3, (30, 50), "copper", sides=10), *console(46, 18, 6)]
    return made((4, 6, 3), solids, group([box(15, 26, 9.4, 29, 40, 10.2, "hot", glow=True)], when=RUN),
                puffs((48, 74, 30), 10, 3, 3, 2, "soot", (1, 0)))


def forest_furnace():
    """A long low tube furnace; wafers of black forest ride out of it on a slow belt. 7 x 4 x 3."""
    solids = [box(22, 4, 10, 90, 20, 40, "gray"), drum("x", (0, 34, 26), 16, (20, 92), "white", sides=20),
              *[drum("x", (0, 34, 26), 17.5, (x, x + 3), "steel_rivet", hollow=14, sides=20) for x in (28, 54, 80)],
              box(92, 16, 14, 108, 20, 38, "belt"), box(4, 16, 14, 20, 20, 38, "belt"), box(40, 50, 22, 72, 62, 30, "vent"), *console(96, 34, 30)]
    trays = [box(94, 20, 18, 104, 22, 34, "steel"), box(95, 22, 19, 103, 27, 33, "soot")]
    ride = slide((1, 0, 0), curve(12, [(0, 0), (10, 5), (12, 5)]))
    return made((7, 4, 3), solids, group(trays, ride, when=RUN), group(trays, when=STILL),
                group([box(34, 28, 8.6, 78, 34, 9.6, "ember", glow=True)], when=RUN))


def graphene_furnace():
    """Copper foil runs off one reel, through a hot chamber and onto another. 6 x 4 x 3."""
    solids = [box(30, 4, 8, 66, 52, 44, "white"), box(30, 28, 7, 66, 34, 8, "graphite"), *[box(x, 4, 20, x + 4, 32, 28, "lamp_amber") for x in (8, 84)],
              box(12, 30, 14, 84, 31, 34, "copper"), box(36, 52, 16, 60, 60, 36, "vent"), *console(68, 38, 20)]
    reels = [g for x in (10, 86) for g in turning([drum("z", (x, 30, 24), 9, (14, 34), "copper", "steel", sides=16), box(x - 9, 29, 13, x + 9, 31, 14, "bright")], "z", (x, 30, 24), 4)]
    return made((6, 4, 3), solids, reels, group([box(38, 36, 7.2, 58, 46, 8.2, "hot", glow=True)], when=RUN))


def bath(liquid):
    def build():
        """An open acid tank under a fume hood with a basket dipping into it. 4 x 4 x 3."""
        solids = [box(6, 4, 8, 58, 10, 42, "gray"), box(6, 10, 8, 58, 28, 11, "white"), box(6, 10, 39, 58, 28, 42, "white"),
                  box(6, 10, 11, 9, 28, 39, "white"), box(55, 10, 11, 58, 28, 39, "white"), box(9, 10, 11, 55, 23, 39, liquid),
                  *[box(x, 4, 43, x + 3, 56, 46, "steel") for x in (4, 56)], box(4, 52, 10, 59, 58, 46, "vent"), *console(14, 36, 46)]
        cage = [box(20, 26, 16, 44, 34, 34, "steel_rivet"), box(31, 34, 24, 33, 52, 26, "bright")]
        dip = slide((0, 1, 0), curve(8, [(0, 6), (3, -10), (5, -10), (8, 6)], ease=True))
        return made((4, 4, 3), solids, group(cage, dip, when=RUN), group(cage, when=STILL))
    return build


def disperser():
    """A kneader bowl with a stirring head. 3 x 3 x 3."""
    at = (22, 0, 24)
    solids = [drum("y", at, 16, (4, 26), "green", sides=20), drum("y", at, 13, (26, 28), "soot", sides=20), box(36, 4, 36, 44, 46, 44, "green"),
              box(18, 40, 20, 44, 46, 30, "green_rivet"), *console(6, 16, 6)]
    head = [drum("y", at, 2, (28, 40), "steel", sides=8), box(14, 28, 22, 30, 31, 26, "bright")]
    return made((3, 3, 3), solids, turning(head, "y", at, 1.2))


def spinner():
    """Fine filaments drawn from a row of nozzles down onto turning bobbins. 6 x 5 x 3."""
    solids = [box(4, 60, 16, 88, 72, 32, "white"), *[box(x, 4, 30, x + 5, 60, 36, "lamp_amber") for x in (4, 84)],
              *[box(x, 30, 23.6, x + .5, 60, 24.4, "soot") for x in range(18, 80, 12)], box(8, 10, 34, 84, 16, 40, "steel"), *console(34, 62, 16)]
    reels = [g for x in range(18, 80, 12) for g in turning([drum("x", (x, 24, 24), 5, (x - 4, x + 4), "soot", "bright", sides=12), box(x - 4.4, 23, 18.6, x + 4.4, 25, 19, "bright")], "x", (x, 24, 24), 1.5)]
    return made((6, 5, 3), solids, reels)


def prepreg():
    """Fibre tows fan out of a creel, pass the resin rollers and wind up as tape. 7 x 4 x 3."""
    solids = [box(4, 4, 8, 22, 46, 40, "gray"), *[box(22, y, 14, 46, y + .6, 34, "soot") for y in (22, 26, 30)], box(46, 4, 12, 66, 20, 36, "white"),
              box(66, 27, 16, 92, 28, 32, "graphite"), *[box(x, 4, 20, x + 4, 30, 28, "lamp_amber") for x in (50, 92)], *console(74, 40, 36)]
    rolls = [g for y in (21, 34) for g in turning([drum("z", (56, y, 24), 6, (12, 36), "steel", "bright", sides=14), box(50, y - 1, 11.4, 62, y + 1, 12, "gray")], "z", (56, y, 24), 2)]
    wind = turning([drum("z", (96, 28, 24), 10, (14, 34), "soot", "steel", sides=16), box(86, 27, 13, 106, 29, 14, "bright")], "z", (96, 28, 24), 3)
    return made((7, 4, 3), solids, rolls, wind)


def layup_table(cross):
    def build():
        """A tape head on a gantry over a flat mould; the quasi head also sweeps across. 7 x 4 x 4."""
        solids = [box(8, 4, 12, 104, 18, 52, "gray"), box(10, 18, 14, 102, 20, 50, "bright"), box(12, 20, 16, 100, 21, 48, "soot"),
                  *[box(8, 4, z, 104, 8, z + 4, "steel") for z in (6, 56)], *console(84, 22, 6)]
        walk = slide((1, 0, 0), curve(10, [(0, 0), (5, 66), (10, 0)], ease=True))
        gantry = [*[box(14, 8, z, 22, 50, z + 4, "lamp_amber") for z in (6, 56)], box(14, 46, 10, 22, 52, 56, "lamp_amber")]
        head = [box(12, 24, 26, 24, 46, 38, "white"), drum("z", (18, 23, 0), 2, (26, 38), "copper", sides=10)]
        moves = [walk, slide((0, 0, 1), curve(2.5, [(0, -10), (1.25, 10), (2.5, -10)]))] if cross else [walk]
        return made((7, 4, 4), solids, group(gantry, walk, when=RUN), group(gantry, when=STILL), group(head, *moves, when=RUN), group(head, when=STILL))
    return build


def vacuum_table():
    """A bagging table with its pump and hoses. 3 x 2 x 3."""
    solids = [box(4, 4, 6, 44, 16, 34, "gray"), box(6, 16, 8, 42, 18, 32, "cyan"), box(6, 4, 36, 30, 18, 46, "green"),
              drum("x", (0, 20, 41), 3, (30, 40), "copper", sides=10), box(38, 16, 34, 40, 20, 42, "copper")]
    return made((3, 2, 3), solids)


def autoclave(long):
    def build():
        """A pressure vessel on saddles; the door end glows while curing. Beam vessel 9 x 4 x 4, panel 6 x 5 x 5."""
        w, h, d = (9, 4, 4) if long else (6, 5, 5)
        r = 24 if long else 32
        y, z, end = 10 + r, d * 8, w * 16
        solids = [*[box(x, 4, z - 16, x + 8, 16, z + 16, "lamp_amber") for x in (28, end - 36)], drum("x", (0, y, z), r, (16, end - 10), "white", sides=24),
                  *[drum("x", (0, y, z), r + 1.6, (x, x + 3), "steel_rivet", hollow=r - 4, sides=24) for x in range(26, end - 16, 30)],
                  drum("x", (0, y, z), r - 4, (8, 16), "white", sides=20), drum("x", (0, y, z), r - 12, (end - 10, end - 4), "steel", sides=16),
                  *console(end - 28, 12, 6)]
        wheel = turning([box(4, y - 10, z - 1, 7, y + 10, z + 1, "bright"), box(4, y - 1, z - 10, 7, y + 1, z + 10, "bright")], "x", (0, y, z), 6)
        heat = group([box(7.2, y - 5, z - 5, 8.2, y + 5, z + 5, "ember", glow=True)], when=RUN)
        return made((w, h, d), solids, wheel, heat)
    return build


def mixed_autoclave():
    """A stubby wide vessel with racks for both shapes. 6 x 4 x 4."""
    c = (0, 32, 32)
    solids = [*[box(x, 4, 16, x + 8, 16, 48, "lamp_amber") for x in (20, 68)], drum("x", c, 22, (14, 84), "white", sides=22),
              *[drum("x", c, 23.6, (x, x + 3), "steel_rivet", hollow=18, sides=22) for x in (26, 48, 70)], drum("x", c, 18, (8, 14), "gray", sides=18),
              box(30, 52, 26, 66, 58, 38, "vent"), *console(70, 12, 8)]
    return made((6, 4, 4), solids, group([box(7.2, 28, 28, 8.2, 36, 36, "ember", glow=True)], when=RUN),
                puffs((48, 58, 32), 5, 2, 3, 2, "puff", (1, 0)))


def pressure_station():
    """Two gas receivers and a compressor. 3 x 4 x 3."""
    solids = [*[drum("y", (x, 0, 30), 9, (4, 52), "gray", sides=16) for x in (12, 34)], *[drum("y", (x, 0, 30), 6, (52, 56), "steel", sides=12) for x in (12, 34)],
              box(10, 4, 6, 36, 20, 18, "green"), drum("x", (0, 58, 30), 2, (10, 36), "copper", sides=8), box(34, 57, 29, 45, 59, 31, "copper")]
    return made((3, 4, 3), solids, turning([drum("z", (23, 14, 0), 5, (4, 6), "bright", sides=6)], "z", (23, 14, 5), 1))


def trim_table(long):
    def build():
        """A router on an arm over the cured part clamped on a rail. Beam 8 x 3 x 3, panel 5 x 3 x 4."""
        w, h, d = (8, 3, 3) if long else (5, 3, 4)
        x, mid = w * 16, d * 8
        half = 6 if long else 18
        solids = [*[box(a, 4, mid - half, a + 6, 16, mid + half, "gray") for a in (8, x // 2, x - 14)], box(6, 16, mid - half, x - 8, 19, mid + half, "soot"),
                  box(0, 4, d * 16 - 8, x, 30, d * 16 - 4, "white"), *console(x - 20, 30, d * 16 - 8)]
        walk = slide((1, 0, 0), curve(8, [(0, 0), (4, x - 36), (8, 0)], ease=True))
        arm = [box(10, 30, mid - 4, 18, 36, d * 16 - 8, "lamp_amber"), drum("y", (14, 0, mid), 2.4, (21, 30), "steel", sides=8)]
        dust = [dict(g, ops=[*g["ops"], walk]) for g in sparks((14, 20, mid), .6, .1, 7, count=5, life=.3, up=2)]
        return made((w, h, d), solids, group(arm, walk, when=RUN), group(arm, when=STILL), dust)
    return build


def beam_scanner():
    """A yoke of probes slides along a beam held in a frame. 8 x 3 x 3."""
    solids = [box(8, 14, 20, 120, 20, 28, "soot"), *[box(a, 4, 18, a + 6, 14, 30, "gray") for a in (10, 60, 112)], box(36, 26, 40, 92, 44, 44, "gray"), box(46, 29, 39.4, 82, 41, 40, "screen", glow=True)]
    yoke = [box(12, 4, 12, 18, 30, 16, "lamp_amber"), box(12, 4, 32, 18, 30, 36, "lamp_amber"), box(12, 28, 12, 18, 33, 36, "lamp_amber"),
            box(13, 21, 22, 17, 28, 26, "cyan")]
    walk = slide((1, 0, 0), curve(9, [(0, 0), (8, 96), (9, 0)]))
    return made((8, 3, 3), solids, group(yoke, walk, when=RUN), group(yoke, when=STILL))


def water_scanner():
    """A shallow immersion tank with a probe rastering over the panel. 5 x 3 x 4."""
    solids = [box(6, 4, 8, 74, 10, 56, "gray"), box(6, 10, 8, 74, 22, 11, "white"), box(6, 10, 53, 74, 22, 56, "white"), box(6, 10, 11, 9, 22, 53, "white"),
              box(71, 10, 11, 74, 22, 53, "white"), box(9, 10, 11, 71, 18, 53, "water"), box(16, 18, 18, 62, 19, 46, "soot"), *console(20, 26, 58)]
    probe = [box(12, 30, 6, 16, 36, 58, "lamp_amber"), box(12, 20, 16, 16, 30, 20, "cyan")]
    walk = slide((1, 0, 0), curve(10, [(0, 0), (5, 52), (10, 0)]))
    cross = slide((0, 0, 1), curve(2, [(0, 0), (1, 26), (2, 0)]))
    return made((5, 3, 4), solids, group(probe[:1], walk, when=RUN), group(probe[1:], walk, cross, when=RUN), group(probe, when=STILL))


def repair_bench():
    """A bench with a heat blanket and lamp over a scarfed patch. 4 x 3 x 3."""
    solids = [box(6, 4, 10, 58, 18, 38, "gray"), box(8, 18, 12, 56, 20, 36, "soot"), box(24, 20, 18, 42, 21, 30, "red"),
              box(6, 4, 40, 10, 40, 44, "steel"), box(6, 38, 20, 36, 42, 44, "steel"), box(22, 34, 18, 40, 38, 30, "vent"), *console(44, 24, 40)]
    return made((4, 3, 3), solids, group([box(24, 33, 20, 38, 34, 28, "hot", glow=True)], when=RUN))


def chopper():
    """Offcuts go into a hopper over a rotating knife drum. 3 x 4 x 3."""
    solids = [box(8, 4, 10, 40, 26, 38, "green"), box(12, 42, 14, 36, 54, 34, "gray"), box(18, 26, 18, 30, 42, 30, "steel"), box(8, 4, 2, 40, 10, 10, "bright")]
    knife = [drum("x", (0, 16, 24), 7, (40, 45), "steel", "bright", sides=8), box(45, 9, 23, 46, 23, 25, "hazard")]
    return made((3, 4, 3), solids, turning(knife, "x", (0, 16, 24), .8))


def bond_jig(w, h, d, skin):
    def build():
        """A clamping jig: the part lies on formers under a press bar that comes down while the glue sets."""
        x, mid = w * 16, d * 8
        solids = [*[box(a, 4, 8, a + 6, 18, d * 16 - 8, "lamp_amber") for a in range(8, x - 10, 24)], box(6, 18, 10, x - 8, 22, d * 16 - 10, skin),
                  *[box(a, 4, d * 16 - 7, a + 4, h * 16 - 6, d * 16 - 3, "white") for a in (4, x - 10)], *console(x // 2 - 6, 26, d * 16 - 6)]
        bar = [box(8, 30, mid - 6, x - 10, 34, mid + 6, "steel_rivet"), box(8, 34, mid - 2, x - 10, 36, d * 16 - 6, "steel")]
        press = slide((0, 1, 0), curve(9, [(0, 0), (2, -7), (7, -7), (9, 0)], ease=True))
        return made((w, h, d), solids, group(bar, press, when=RUN), group(bar, when=STILL))
    return build


BLOCKS_AT = {"nano_cvd_short_t6": fluidised_bed, "nano_cvd_long_t6": forest_furnace, "nano_cvd_graphene_t6": graphene_furnace,
             "nano_wash_short_t6": bath("slurry"), "nano_wash_long_t6": bath("froth"), "nano_etch_t6": bath("water"),
             "nano_disperser_t6": disperser, "nano_spinner_t6": spinner, "comp_prepreg_t6": prepreg,
             "comp_layup_uni_t6": layup_table(False), "comp_layup_quasi_t6": layup_table(True), "comp_vacuum_table": vacuum_table,
             "comp_autoclave_beam_t6": autoclave(True), "comp_autoclave_panel_t6": autoclave(False), "comp_autoclave_mixed_t6": mixed_autoclave,
             "comp_pressure_station": pressure_station, "comp_trim_beam_t6": trim_table(True), "comp_trim_panel_t6": trim_table(False),
             "comp_ndt_beam_t6": beam_scanner, "comp_ndt_panel_t6": water_scanner, "comp_repair_t6": repair_bench,
             "comp_chopper_t6": chopper, "comp_wing_bond_t6": bond_jig(8, 3, 3, "bright"), "comp_blade_bond_t6": bond_jig(5, 3, 2, "soot"),
             "comp_tank_bond_t6": bond_jig(6, 4, 4, "white")}
RIGS = {name.removesuffix("_t6"): make for name, make in BLOCKS_AT.items()}
BLOCKS = {name: name.removesuffix("_t6") for name in BLOCKS_AT}
CELLS = "shape"
