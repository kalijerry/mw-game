"""铝厂区的厂外造型：矿石料场、红泥堆场、厂房北面的烟囱筒仓整流站冷却塔；由 gen_campus_alum.py 调用。"""
from campus_water_yard import office

MUD, ORE = "red_sand", "red_sand"


def ore_yard(s, x0, z0):
    """三条铝土矿长料堆，一台跨在料堆上的取料机。"""
    s.box((x0 - 2, x0 + 52), 0, (z0 - 2, z0 + 52), "gravel")
    for n in range(3):
        z = z0 + 8 + 17 * n
        for x in range(x0 + 3, x0 + 48):
            crest = 7 - max(0, abs(x - x0 - 25) - 16)
            for d in range(-6, 7):
                if crest - abs(d) > 0:
                    s.box(x, (1, crest - abs(d)), z + d, ORE)
    x = x0 + 34
    for z in (z0, z0 + 50):
        s.box((x, x + 2), (1, 12), z, "dye_yellow")
    s.box((x, x + 2), 13, (z0, z0 + 50), "dye_yellow"), s.box(x + 1, (9, 12), z0 + 25, "metal_block")


def red_mud(s, x0, z0):
    """红泥堆场：土堤围起的两格浅池。"""
    s.box((x0 - 2, x0 + 52), (0, 3), (z0 - 2, z0 + 34), "gravel")
    for a, b in ((x0, x0 + 24), (x0 + 27, x0 + 50)):
        s.box((a, b), (1, 3), (z0, z0 + 32), "air"), s.box((a, b), (0, 1), (z0, z0 + 32), MUD)
        s.box((a + 4, b - 6), 1, (z0 + 6, z0 + 22), "water")


def smelter_back(s):
    """大厂房北面和东北角：两根大烟囱、三只氧化铝筒仓、一排整流变压器、冷却塔。"""
    for x in (-30, 6):
        s.stack(x, -96, 3, 56, "concrete", "dye_red")
    for n in range(3):
        s.tank(66 + 14 * n, -100, 5, 22, "panel", "dye_blue")
    for n in range(5):
        x = -10 + 9 * n
        if x == 6 - 9 or abs(x - 6) < 6:
            continue
        s.box((x, x + 4), (1, 4), (-86, -82), "iron_block"), s.box((x + 1, x + 3), (5, 6), (-85, -83), "copper_block")
        for d in (0, 4):
            s.box(x + d, (1, 8), -80, "plant_column")
    s.pipe_rack((-44, -76), (100, -76), 8, ["panel", "dye_blue", "copper_block"])
    cx, cz = 122, -66
    for y in range(1, 26):
        r = 11 - min(y, 16) * 0.3 + max(0, y - 16) * 0.25
        s.ring(cx, cz, r, y, "concrete", 1.2)
    s.disc(cx, cz, 9, 1, "water")


def office_block(s, x, z):
    office(s, x, z)
