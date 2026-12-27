"""The steam-age coking and steelmaking furnaces: brick and riveted iron, a few blocks each.

All stand on the ground with their fronts to the north."""
from pack_rig_kit import box, drum, group, puffs, rig
from pack_rigs_works import RUN


def chimney(x, z, y0, y1, r=5):
    """A brick stack with an iron band under its lip."""
    return [drum("y", (x, 0, z), r, (y0, y1), "brick", "soot", sides=12), drum("y", (x, 0, z), r + 1, (y1 - 5, y1 - 2), "graphite", sides=12)]


def coke_oven():
    """Three narrow chambers side by side, each behind its own door, and the gas main along their tops."""
    still = [box(0, 0, 2, 48, 30, 32, "brick", up="stone"), box(0, 30, 6, 48, 33, 28, "graphite")]
    doors, fire = [], []
    for k in range(3):
        x = 2 + 16 * k
        doors += [box(x + 1, 2, .8, x + 11, 24, 2, "cast_rivet"), box(x + 4, 12, .2, x + 8, 14, .8, "bright")]
        fire.append(box(x + 3, 18, .5, x + 9, 21, .8, "hot", glow=True))
    main = [drum("x", (0, 39, 20), 3.5, (4, 44), "cast", "graphite", sides=10), *[drum("y", (x, 0, 20), 2.2, (33, 39), "cast", sides=8) for x in (8, 24, 40)]]
    return rig((3, 3, 2), group([*still, *doors, *main, *chimney(42, 27, 33, 48)]), group(fire, when=RUN), *puffs((42, 48, 27), 14, 4, 3, 4, tex="smoke", drift=(3, -2)))


def gas_boiler():
    """A water drum lying over a brick gas hearth."""
    still = [box(1, 0, 2, 31, 12, 30, "brick"), box(10, 2, 1, 22, 9, 2, "cast_rivet"), drum("x", (0, 20, 16), 9, (3, 29), "cast_rivet", "graphite", sides=16),
             *[drum("x", (0, 20, 16), 9.6, (x, x + 2), "brass", sides=16) for x in (6, 24)], drum("y", (16, 0, 16), 3, (28, 32), "brass", sides=10)]
    fire = [box(12, 3, .6, 20, 7, 1, "hot", glow=True)]
    return rig((2, 2, 2), group(still), group(fire, when=RUN), *puffs((16, 30, 16), 6, 3, 2, 3, tex="puff"))


def tunnel_kiln():
    """A long low vault the green bricks creep through on a car."""
    walls = [box(4, 0, 2, 60, 22, 6, "brick"), box(4, 0, 26, 60, 22, 30, "brick"), box(4, 22, 2, 60, 26, 30, "brick", up="stone"), box(10, 26, 8, 54, 29, 24, "brick")]
    rails = [box(0, 0, z, 64, 1.5, z + 2, "steel") for z in (10, 20)]
    car = [box(6, 2, 9, 20, 6, 23, "graphite"), box(7, 6, 10, 19, 12, 22, "stone")]
    glow = [box(24, 2, 6, 44, 10, 6.6, "hot", glow=True), box(24, 2, 25.4, 44, 10, 26, "hot", glow=True)]
    return rig((4, 2, 2), group([*walls, *rails, *car, *chimney(52, 16, 26, 32, 4)]), group(glow, when=RUN), *puffs((52, 32, 16), 10, 3, 3, 4, tex="smoke", drift=(3, -2)))


def hot_stove():
    """A tall domed tower of checker brick that stores heat for the blast."""
    at = (16, 0, 16)
    still = [drum("y", at, 14, (0, 62), "cast_rivet", "graphite", sides=18), *[drum("y", at, 15, (y, y + 3), "graphite", sides=18) for y in (4, 30, 56)],
             drum("y", at, 11, (62, 70), "cast_rivet", sides=18), drum("y", at, 7, (70, 75), "cast", sides=14), drum("y", at, 3, (75, 80), "brass", sides=10),
             box(10, 6, .6, 22, 18, 3, "brick")]
    fire = [box(13, 8, .2, 19, 14, .6, "hot", glow=True)]
    return rig((2, 5, 2), group(still), group(fire, when=RUN))


def blast_furnace():
    """A shaft that swells and narrows again, fed at the top and tapped at the foot."""
    at = (24, 0, 24)
    courses = [(0, 16, 20), (16, 34, 22), (34, 52, 19), (52, 68, 16), (68, 80, 13)]
    still = [drum("y", at, r, (y0, y1), "brick" if y0 == 0 else "cast_rivet", "graphite", sides=20) for y0, y1, r in courses]
    still += [drum("y", at, r + 1.4, (y1 - 3, y1), "graphite", sides=20) for _, y1, r in courses]
    still += [drum("y", at, 9, (80, 86), "hazard", "soot", sides=14), drum("y", at, 14, (86, 92), "cast", "soot", hollow=9, sides=16),
              box(18, 0, 1, 30, 14, 5, "brick"), box(21, 0, 0, 27, 3, 4, "soot"),
              drum("y", (42, 0, 24), 3, (30, 96), "cast", "graphite", sides=10), drum("x", (0, 76, 24), 3, (36, 42), "cast", sides=10)]
    tap = [box(20, 5, .6, 28, 11, 1, "hot", glow=True), box(22, 3, 0, 26, 4, 4, "hot", glow=True)]
    return rig((3, 6, 3), group(still), group(tap, when=RUN), *puffs((24, 90, 24), 6, 4, 3, 5, tex="smoke", drift=(3, -2)))


def desulfur_ladle():
    """A brick-lined ladle with a lance that drives lime down into the iron."""
    at = (16, 0, 16)
    still = [box(4, 0, 4, 28, 3, 28, "graphite"), drum("y", at, 11, (3, 20), "cast_rivet", sides=16), drum("y", at, 13, (17, 21), "cast", hollow=9, sides=16),
             box(2, 0, 26, 6, 32, 30, "steel_rivet"), box(2, 29, 14, 18, 32, 30, "steel_rivet"), drum("y", at, 1.6, (20, 30), "bright", sides=8)]
    melt = [drum("y", at, 9, (19, 20.4), "hot", glow=True, sides=16)]
    return rig((2, 2, 2), group(still), group(melt, when=RUN), *puffs((16, 22, 16), 8, 2, 3, 3, tex="smoke", drift=(2, -2)))


def converter():
    """A pear of riveted plate hung on two trunnions, roaring at the mouth while the air goes through."""
    at = (24, 0, 24)
    frames = [box(0, 0, 16, 7, 34, 32, "steel_rivet"), box(41, 0, 16, 48, 34, 32, "steel_rivet"), drum("x", (0, 30, 24), 4, (3, 45), "bright", "graphite", sides=10)]
    vessel = [drum("y", at, 12, (10, 18), "cast_rivet", sides=18), drum("y", at, 17, (18, 42), "cast_rivet", sides=20), drum("y", at, 18.4, (27, 33), "graphite", hollow=15, sides=20),
              drum("y", at, 13, (42, 50), "cast_rivet", sides=18), drum("y", at, 10, (50, 56), "cast", "soot", hollow=6, sides=14)]
    wind = [drum("y", at, 5, (0, 10), "brass", sides=10)]
    flame = [drum("y", at, 6, (54, 57), "hot", glow=True, sides=12), drum("y", at, 3.5, (57, 63), "hot", glow=True, sides=10)]
    return rig((3, 4, 3), group([*frames, *vessel, *wind]), group(flame, when=RUN), *puffs((24, 58, 24), 6, 3, 2, 5, tex="spark", drift=(3, 2)))


def quench_tower():
    """A short brick chimney over a track; the car of red coke is doused under it and steam boils off."""
    still = [box(2, 0, 2, 30, 20, 6, "brick"), box(2, 0, 26, 30, 20, 30, "brick"), box(4, 20, 4, 28, 48, 28, "brick", up="stone"), box(2, 0, 10, 30, 2, 12, "steel"), box(2, 0, 20, 30, 2, 22, "steel")]
    coke = [box(8, 3, 9, 24, 10, 23, "hot", glow=True)]
    return rig((2, 3, 2), group(still), group(coke, when=RUN), *puffs((16, 48, 16), 14, 5, 3, 3, tex="puff"))


def dry_quencher():
    """A sealed steel drum the coke cools in, with its own waste heat boiler beside it."""
    at = (16, 0, 16)
    still = [drum("y", at, 13, (0, 52), "cast_rivet", "graphite", sides=18), drum("y", at, 6, (52, 60), "brass", sides=12),
             box(32, 0, 6, 46, 40, 26, "cast_rivet"), box(34, 40, 8, 44, 46, 24, "brass"), drum("x", (0, 30, 16), 3, (28, 34), "cast", sides=10)]
    lamp = [box(36, 30, 5.4, 42, 34, 6, "hot", glow=True)]
    return rig((3, 4, 2), group(still), group(lamp, when=RUN))


def gas_scrubber():
    """Two slim towers in series with the gas pipe looping over their heads."""
    still = [box(0, 0, 4, 32, 4, 28, "stone")]
    for x in (8, 24):
        still += [drum("y", (x, 0, 16), 6.5, (4, 52), "cast_rivet", "graphite", sides=14), drum("y", (x, 0, 16), 7.2, (20, 23), "brass", sides=14), drum("y", (x, 0, 16), 7.2, (38, 41), "brass", sides=14)]
    still += [drum("x", (0, 55, 16), 2.2, (6, 26), "brass", sides=8), *[drum("y", (x, 0, 16), 2.2, (52, 55), "brass", sides=8) for x in (8, 24)]]
    return rig((2, 4, 2), group(still))


def sinter_machine():
    """A long grate under an ignition hood; the bed glows as it leaves the burners."""
    still = [box(2, 0, 4, 62, 8, 28, "graphite"), box(2, 8, 4, 62, 10, 8, "steel_rivet"), box(2, 8, 24, 62, 10, 28, "steel_rivet"),
             box(8, 14, 3, 26, 26, 29, "brick", up="stone"), *chimney(52, 16, 10, 40, 4)]
    bed = [box(26, 8, 8, 60, 9.4, 24, "hot", glow=True)]
    return rig((4, 3, 2), group(still), group(bed, when=RUN), *puffs((52, 40, 16), 8, 3, 3, 3, tex="smoke", drift=(3, -2)))


def water_softener():
    """Two resin columns beside the open tub the salt is stirred in."""
    still = [box(0, 0, 4, 32, 3, 28, "stone")]
    for x in (8, 22):
        still += [drum("y", (x, 0, 11), 5.5, (3, 38), "cast_rivet", "brass", sides=14), drum("y", (x, 0, 11), 1.5, (38, 42), "brass", sides=8)]
    still += [box(6, 40, 10, 24, 42, 12, "brass"), drum("y", (16, 0, 23), 5, (3, 14), "brick", hollow=3, sides=12)]
    return rig((2, 3, 2), group(still))


def hp_boiler():
    """A thick riveted drum over a long hearth, banded for the pressure, with a brass dome."""
    still = [box(2, 0, 4, 46, 16, 28, "brick"), box(16, 2, 3, 32, 12, 4, "cast_rivet"), drum("x", (0, 26, 16), 11, (4, 44), "cast_rivet", "graphite", sides=18),
             *[drum("x", (0, 26, 16), 11.8, (x, x + 3), "steel_rivet", sides=18) for x in (8, 22, 37)], drum("y", (24, 0, 16), 5, (36, 44), "brass", sides=12),
             *chimney(41, 24, 16, 48, 3)]
    fire = [box(19, 4, 2.4, 29, 10, 3, "hot", glow=True)]
    return rig((3, 3, 2), group(still), group(fire, when=RUN), *puffs((41, 48, 24), 12, 3, 3, 3, tex="smoke", drift=(3, -2)))


def reducing_station():
    """A header pipe stepping down through a wheel valve into a fatter one."""
    still = [box(2, 0, 6, 6, 14, 10, "steel_rivet"), box(26, 0, 6, 30, 14, 10, "steel_rivet"), drum("x", (0, 12, 8), 2.5, (0, 14), "brass", sides=10),
             drum("x", (0, 12, 8), 4, (18, 32), "cast_rivet", "brass", sides=14), box(12, 8, 4, 20, 16, 12, "cast_rivet"),
             drum("y", (16, 0, 8), 1, (16, 22), "bright", sides=6), drum("y", (16, 0, 8), 5, (22, 23.5), "hazard", hollow=3.5, sides=14)]
    return rig((2, 2, 1), group(still))


def steam_dryer():
    """A brick drying shed with racks behind an open front and steam coils along the floor."""
    still = [box(0, 0, 28, 48, 28, 32, "brick"), box(0, 0, 0, 4, 28, 28, "brick"), box(44, 0, 0, 48, 28, 28, "brick"), box(0, 28, 0, 48, 31, 32, "brick", up="stone"),
             *[box(6, y, 6, 42, y + 1, 26, "steel") for y in (10, 19)], *[drum("x", (0, 3, z), 1.5, (4, 44), "brass", sides=8) for z in (8, 14, 20)]]
    racks = [box(8 + 9 * k, y, 8, 14 + 9 * k, y + 3, 24, "stone") for k in range(4) for y in (11, 20)]
    return rig((3, 2, 2), group([*still, *racks]), *puffs((24, 31, 16), 8, 3, 3, 3, tex="puff"))


def ingot_mould():
    """A bench of iron moulds filled one after another."""
    still = [box(2, 0, 4, 46, 8, 28, "brick"), box(1, 8, 3, 47, 11, 29, "cast_rivet")]
    still += [box(5 + 10 * k, 11, z, 12 + 10 * k, 13, z + 9, "graphite") for k in range(4) for z in (6, 18)]
    melt = [box(6 + 10 * k, 13, z + 1, 11 + 10 * k, 13.6, z + 8, "hot", glow=True) for k in range(4) for z in (6, 18)]
    return rig((3, 1, 2), group(still), group(melt, when=RUN))


RIGS = {name: make for name, make in (("steam_coke_oven", coke_oven), ("gas_boiler", gas_boiler), ("tunnel_kiln", tunnel_kiln), ("hot_stove", hot_stove),
                                      ("iron_blast_furnace", blast_furnace), ("desulfur_ladle", desulfur_ladle), ("steel_converter", converter), ("acid_converter", converter), ("ingot_mould", ingot_mould),
                                      ("quench_tower", quench_tower), ("dry_quencher", dry_quencher), ("gas_scrubber", gas_scrubber), ("sinter_machine", sinter_machine),
                                      ("water_softener", water_softener), ("hp_boiler", hp_boiler), ("reducing_station", reducing_station), ("steam_dryer", steam_dryer))}
# 造型名要全主题唯一：钢铁厂已经用了 coke_oven。
# 只有焦炉的造型名带前缀；蒸汽烘房的方块键本来就叫 steam_dryer。
BLOCKS = {("coke_oven" if name == "steam_coke_oven" else name): name for name in RIGS}
