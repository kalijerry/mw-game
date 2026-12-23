"""面板厂区的两栋厂房：超大的面板厂房和起步用的面板车间。两栋都能开工，也各导出一张一键图纸。"""
from campus_car_halls import show_windows
from campus_car_yard import BLUE, WHITE
from campus_clean import FLOOR, WALL, entrance, litho_hood, litho_room, strips
from campus_hall import Hall, stations

KIND = stations("display")
COAT, EXPOSE, ETCH, CELL, BOND, TEST = (f"dp_{k}_t5" for k in ("coater", "stepper", "etcher", "cell_line", "bonder", "tester"))
EVAPORATE, SEAL, BOND_THIN = (f"dp_{k}_t6" for k in ("evaporator", "sealer", "bonder"))
LOAD = "plant_loader"
TERMINAL = "plant_terminal_display"
# 罐里灌的量够样板连着跑一个多小时。
SUPPLY = 2_000_000
# 洁净度要稳过 70，过滤单元比光伏厂还密。
CELLS_PER_FILTER = 2400


def groups(hall, kinds, left, z, times, gap=3):
    """同一组工位连摆几组，组和组之间留一条过道。返回东头。"""
    for _ in range(times):
        left = hall.row(kinds, left, z, KIND) + gap
    return left - gap


def cassettes(s, xs, z):
    """玻璃料架：一格格立着的大玻璃，沿过道排成一排。"""
    for x in range(xs[0], xs[1] - 3, 5):
        s.box((x, x + 3), 1, (z, z + 2), WHITE), s.box((x, x + 3), 5, (z, z + 2), WHITE)
        for d in (0, 3):
            s.box(x + d, (2, 4), (z, z + 2), "plant_column")
        s.box((x + 1, x + 2), (2, 4), (z, z + 2), "glass_blue")


def display_hall(s):
    """面板厂房：北面镀膜、曝光、刻蚀三道共用工序，中间液晶屏的成盒和贴合，南面自发光屏的蒸镀和封装。"""
    xs, zs = (-72, 62), (-112, -12)
    s.hall(xs, zs, 18, accent=BLUE, bay=15, bands=(), wall=WALL, floor=FLOOR)
    hall = Hall(s, "display_hall", xs, zs, 19, TERMINAL)
    show_windows(s, xs, zs[1], (2, 10), 15)
    s.trusses(xs, zs, 17, 15)
    for z in (-107, -98, -86, -74, -61, -50, -36, -25, -17):
        strips(s, xs, z, 15, 19)
    # 曝光机单独关在黄光间里，东头和南面各留开口。
    litho_room(s, (-70, -20), (-98, -84), 10, (-96, -91, -86), ((-20, (-88, -86)), ((-47, -44), -84)))
    groups(hall, [COAT] * 4, -67, -102, 2)
    groups(hall, [EXPOSE] * 4, -67, -89, 3)
    groups(hall, [ETCH] * 4, -67, -78, 2)
    groups(hall, [LOAD, CELL, CELL, CELL], -67, -66, 2)
    groups(hall, [LOAD, BOND, BOND, TEST, TEST], -67, -55, 3)
    groups(hall, [EVAPORATE] * 4, -67, -41, 2)
    groups(hall, [LOAD, SEAL, SEAL, SEAL], -67, -29, 2)
    hall.row([LOAD, BOND_THIN, BOND_THIN, BOND_THIN], 7, -29, KIND)
    cassettes(s, (-66, -10), -21), cassettes(s, (6, 58), -21)
    goods = [("substrate_glass", 2048)] * 4 + [(k, 2048) for k in ("copper_plate", "ic_g2", "plate_plastic", "powder_carbon", "powder_aluminum", "ic_g3")]
    for n, (item, count) in enumerate(goods):
        hall.feed("west", -108 + 4 * n, item, count)
    for n, fluid in enumerate(("distilled_water", "solvent", "naphtha", "nitrogen")):
        hall.pour("west", -64 + 4 * n, fluid, SUPPLY)
    hall.ship("east", -24)
    entrance(s, 4, zs[1])
    return hall.finish(door=-5, per_filter=CELLS_PER_FILTER)


def display_shop(s):
    """面板车间：一条小尺寸液晶屏线，每道工序一台。"""
    xs, zs = (82, 128), (-54, -12)
    s.hall(xs, zs, 13, accent=BLUE, bay=9, bands=((10, 11),), wall=WALL, floor=FLOOR)
    hall = Hall(s, "display_shop", xs, zs, 14, TERMINAL)
    show_windows(s, xs, zs[1], (2, 7), 9)
    s.trusses(xs, zs, 12, 9)
    for z in (-36, -19):
        strips(s, xs, z, 11, 14)
    litho_hood(s, (99, 107), (-49, -41), (7, 10))
    hall.row([COAT, EXPOSE, ETCH], 87, -41, KIND)
    hall.row([CELL, LOAD, BOND, TEST], 87, -24, KIND)
    for z, (item, count) in zip((-50, -46, -42, -38), (("substrate_glass", 2048), ("copper_plate", 512), ("ic_g2", 1024), ("plate_plastic", 1024))):
        hall.feed("west", z, item, count)
    for n, fluid in enumerate(("distilled_water", "solvent", "naphtha")):
        hall.pour("west", -32 + 4 * n, fluid, SUPPLY)
    hall.ship("east", -20)
    entrance(s, 114, zs[1])
    return hall.finish(door=105, per_filter=CELLS_PER_FILTER)


HALLS = (display_shop, display_hall)
