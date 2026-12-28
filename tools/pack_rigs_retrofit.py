"""换代工位和它们要挨着的配套组件。每种工位一个主体造型，三个方向只换饰带和随身的那件设备。"""
from pack_rig_kit import box, drum, group, lamp, puffs, rig, spin

# 主体、占几格（东西、上下、南北）。
SIZES = {
    "converter": (4, 4, 3), "cell": (4, 3, 6), "reduction": (5, 5, 9), "kiln": (12, 7, 7),
    "melter": (10, 8, 8), "cracker": (9, 12, 9), "etcher": (6, 3, 3),
}
BAND = {"fast": "red", "saver": "green", "lean": "brass"}


def deck(w, d, band):
    """带方向色护沿的底座。"""
    return [box(0, 0, 0, w, 3, d, "cast_rivet"), box(0, 3, 0, w, 4, 1.2, band), box(0, 3, d - 1.2, w, 4, d, band),
            box(0, 3, 0, 1.2, 4, d, band), box(w - 1.2, 3, 0, w, 4, d, band)]


def posts(w, d, h, inset=2.5):
    return [box(x - 1.2, 3, z - 1.2, x + 1.2, h, z + 1.2, "steel_rivet")
            for x in (inset, w - inset) for z in (inset, d - inset)]


def extra(kind, w, h, d):
    """方向设备：提速是一只高压气罐，节电是一排变频柜，省料是一只回收斗。"""
    if kind == "fast":
        return [drum("y", (w - 7, 0, d - 7), 4.5, (3, h * .7), "bright", "steel", sides=12),
                drum("y", (w - 7, 0, d - 7), 1.4, (h * .7, h * .85), "copper", sides=8)]
    if kind == "saver":
        return [box(w - 12, 3, d - 6 - 8 * i, w - 2, 19, d - 1 - 8 * i, "gray", north="vent") for i in range(2)]
    return [drum("y", (w - 8, 0, d - 8), 6, (h * .35, h * .55), "brass", hollow=4.5, sides=12),
            drum("y", (w - 8, 0, d - 8), 2.4, (3, h * .35), "steel", sides=10)]


def converter(w, h, d, band):
    c = (w / 2, 0, d / 2)
    still = [drum("y", c, d * .32, (14, h * .72), "brick", "cast", sides=16),
             drum("y", c, d * .33, (h * .45, h * .5), band, sides=16),
             drum("y", c, d * .18, (h * .72, h * .84), "cast_rivet", hollow=d * .1, sides=12),
             box(w / 2 - 1.6, h * .84, d / 2 - 1.6, w / 2 + 1.6, h - 1, d / 2 + 1.6, "copper"), *posts(w, d, h - 4)]
    still += [box(1.3, h - 6, z, w - 1.3, h - 4, z + 2.4, "steel") for z in (1.3, d - 3.7)]
    moving = [group([drum("x", (0, h * .4, d / 2), 3.5, (3, 9), "bright", sides=8)], spin("x", (0, h * .4, d / 2), .6))]
    return still, moving + puffs((w / 2, h - 2, d / 2), 14, 5, 5, 2.5, "smoke", (6, 4))


def cell(w, h, d, band):
    still = [box(4, 3, 4, w - 4, h * .5, d - 4, "cast_rivet"), box(4, h * .5, 4, w - 4, h * .56, d - 4, band)]
    still += [box(7, h * .56, z, w - 7, h * .62, z + 3, "copper") for z in range(8, d - 10, 7)]
    still += [box(x, 3, 4, x + 2, h - 3, 6, "steel") for x in (4, w - 6)]
    still += [box(4, h - 5, 4, w - 4, h - 3, 7, "bright")]
    moving = [group([box(w / 2 - 5, h - 9, 5, w / 2 + 5, h - 5, 9, "hazard")])]
    return still, moving + puffs((w / 2, h * .7, d / 2), 8, 4, 3, 1.4, "puff", (4, 0))


def reduction(w, h, d, band):
    still = [box(5, 3, 5, w - 5, h * .35, d - 5, "graphite"), box(5, h * .35, 5, w - 5, h * .39, d - 5, band)]
    still += [box(12, h * .39, z, w - 12, h * .55, z + 8, "cast_rivet") for z in range(10, d - 16, 13)]
    still += [box(6, h * .72, 8, w - 6, h * .76, d - 8, "copper"), *posts(w, d, h - 6)]
    still += [box(w / 2 - 2, h * .55, z, w / 2 + 2, h * .72, z + 3, "copper") for z in range(12, d - 14, 13)]
    moving = [group([drum("y", (w / 2, 0, d / 2), 6, (h - 10, h - 7), "steel", sides=8)],
                    spin("y", (w / 2, 0, d / 2), .8))]
    return still, moving + [group([box(8, h * .39, 6, w - 8, h * .41, d - 6, "hot", glow=True)], when=["run"])]


def kiln(w, h, d, band):
    axis = (0, h * .48, d * .45)
    still = [drum("x", axis, d * .24, (10, w - 34), "brick", "cast", sides=18)]
    still += [drum("x", axis, d * .26, (x, x + 4), band, sides=18) for x in range(22, w - 44, 34)]
    still += [box(x, 3, d * .28, x + 7, h * .26, d * .62, "cast_rivet") for x in range(20, w - 46, 34)]
    still += [box(w - 36, 3, 8, w - 8, h - 8, d - 24, "brick"), box(w - 36, h - 8, 8, w - 8, h - 5, d - 24, "cast"),
              drum("y", (6, 0, d * .45), 5, (3, h - 2), "cast_rivet", hollow=3.2, sides=12)]
    moving = [group([drum("x", axis, d * .27, (w * .4, w * .4 + 3), "steel_rivet", sides=9)], spin("x", axis, .5))]
    return still, moving + puffs((6, h - 1, d * .45), 18, 6, 6, 3, "smoke", (7, 5))


def melter(w, h, d, band):
    still = [box(8, 3, 8, w - 40, h * .45, d - 8, "brick"), box(8, h * .45, 8, w - 40, h * .5, d - 8, band),
             box(14, h * .5, 14, w - 46, h * .62, d - 14, "stone"), box(w - 40, 3, d * .3, w - 22, h * .3, d * .7, "cast_rivet")]
    still += [drum("y", (x, 0, d - 14), 5, (h * .45, h - 3), "brick", "cast", hollow=3, sides=12) for x in (20, w - 52)]
    still += posts(w, d, h * .7)
    moving = [group([box(w - 39, h * .3, d * .36, w - 23, h * .33, d * .64, "hot", glow=True)], when=["run"])]
    moving += [group([drum("z", (x, h * .7, 0), 7, (5, 8), "steel", sides=10)], spin("z", (x, h * .7, 0), 1.4))
               for x in (24, w - 56)]
    return still, moving + puffs((20, h - 2, d - 14), 20, 6, 6, 3, "smoke", (7, 5))


def cracker(w, h, d, band):
    tall = lambda x, z, r, top: [drum("y", (x, 0, z), r, (3, top), "steel", "cast", sides=16),
                                 *[drum("y", (x, 0, z), r + 1, (y, y + 2), band, sides=16) for y in range(30, int(top) - 8, 36)]]
    still = tall(w * .3, d * .35, 17, h - 4) + tall(w * .68, d * .6, 12, h * .72)
    still += [drum("x", (0, h * .6, d * .45), 3.5, (w * .3, w * .68), "copper", sides=10),
              drum("z", (w * .3, h * .3, 0), 3.5, (d * .35, d * .85), "copper", sides=10),
              box(w * .1, 3, d * .72, w * .5, 26, d * .92, "cast_rivet"), *posts(w, d, h * .4)]
    flame = group([box(w * .3 - 2, h - 4, d * .35 - 2, w * .3 + 2, h - 1, d * .35 + 2, "fire", glow=True)], when=["run"])
    return still, [flame] + puffs((w * .68, h * .74, d * .6), 24, 5, 6, 3, "puff", (8, 4))


def etcher(w, h, d, band):
    still = [box(3, 3, 8, w - 16, 16, d - 8, "white"), box(3, 16, 8, w - 16, 18, d - 8, band)]
    still += [box(x, 18, 10, x + 16, 30, d - 10, "gray", north="vent") for x in range(8, w - 34, 22)]
    still += [box(x, 30, d / 2 - 2, x + 4, h - 4, d / 2 + 2, "copper") for x in range(14, w - 34, 22)]
    moving = [group([drum("z", (x, 19, 0), 2.2, (5, 7.8), "bright", sides=8)], spin("z", (x, 19, 0), 2))
              for x in range(12, w - 20, 14)]
    return still, moving + [group([box(8, 18.2, 10.2, w - 20, 18.6, d - 10.2, "hot", glow=True)], when=["run"])]


BODIES = {f.__name__: f for f in (converter, cell, reduction, kiln, melter, cracker, etcher)}


def station(shape, kind):
    def make():
        size = SIZES[shape]
        w, h, d = (16 * n for n in size)
        band = BAND[kind]
        still, moving = BODIES[shape](w, h, d, band)
        return rig(size, group(deck(w, d, band) + still + extra(kind, w, h, d)), *moving, lamp(w - 3, 4, 3))
    return make


def air_station():
    still = [*deck(16, 16, "red"), drum("x", (0, 8, 10), 4, (2, 14), "bright", "steel", sides=12),
             box(3, 3, 2, 13, 9, 5, "red"), box(4, 9, 2.5, 7, 13, 4.5, "vent")]
    return rig((1, 1, 1), group(still), group([drum("z", (10, 11, 0), 2.6, (2, 3.4), "steel", sides=6)],
                                              spin("z", (10, 11, 0), 1.8)))


def vfd_cabinet():
    still = [*deck(16, 16, "green"), box(2, 3, 4, 14, 15, 13, "gray", north="vent"),
             box(4, 11, 3.4, 12, 13.5, 4.2, "graphite")]
    return rig((1, 1, 1), group(still), lamp(13, 15, 5))


def feeder():
    still = [*deck(16, 16, "brass"), drum("y", (8, 0, 8), 6, (8, 15), "brass", hollow=4.6, sides=10),
             drum("y", (8, 0, 8), 2.4, (3, 8), "steel", sides=8), box(8, 3, 1.5, 11, 6, 8, "cast")]
    return rig((1, 1, 1), group(still))


def heat(band):
    """余热回收：铸坯辊道上罩一只汽包，顶上引出蒸汽管。"""
    def make():
        w, d, h = 64, 48, 48
        still = [*deck(w, d, "red"), box(4, 3, 10, w - 4, 12, d - 10, "cast_rivet"),
                 box(4, 12, 10, w - 4, 14, d - 10, band), *posts(w, d, 30),
                 drum("x", (0, 32, d / 2), 10, (8, w - 8), "bright", "steel", sides=14),
                 drum("y", (w - 14, 0, d / 2), 2.4, (40, h - 1), "copper", sides=8)]
        still += [drum("z", (x, 15, 0), 3, (11, d - 11), "steel", sides=8) for x in range(10, w - 6, 9)]
        moving = [group([box(8, 17, 16, w - 8, 18.5, d - 16, "hot", glow=True)], when=["run"])]
        return rig((4, 3, 3), group(still), *moving, *puffs((w - 14, h - 2, d / 2), 10, 4, 3, 1.6, "puff", (5, 3)),
                   lamp(w - 3, 4, 3))
    return make


RIGS = {f"retrofit_{s}_{k}": station(s, k) for s in SIZES for k in BAND}
RIGS.update(retrofit_air_station=air_station, retrofit_vfd_cabinet=vfd_cabinet, retrofit_feeder=feeder)
RIGS.update({f"retrofit_heat_{p}": heat(b) for p, b in
             (("steel", "gray"), ("copper", "copper"), ("alum", "white"), ("cement", "brass"))})
BLOCKS = {name: name for name in RIGS}
