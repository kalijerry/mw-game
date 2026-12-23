"""铝厂区的两栋厂房：整排电解槽的大铝厂房和起步用的铝车间。两栋都通电上料，进场就在生产。"""
from campus_car_halls import show_windows
from campus_car_yard import BLUE
from campus_hall import Hall, stations

KIND = stations("alum")
DIGEST, PRECIPITATE, CALCINE, CELL, CAST, MILL, PRESS = (
    f"alum_{k}_t4" for k in ("digester", "precipitator", "calciner", "cell", "caster", "mill", "press")
)
LOAD = "plant_loader"
TERMINAL = "plant_terminal_alum"
# 罐里灌的水够样板连着跑很久。
SUPPLY = 2_000_000


def rows(hall, kind, left, z, groups, gap=3):
    """同一排摆几组，每组自带一台控制柜和配电柜，组间留过道；`kind` 是这座厂的工位表。"""
    for kinds in groups:
        left = hall.row(kinds, left, z, kind) + gap


def supply(hall, top, piles):
    """西墙供料：铝土矿、碱块、焦炭的抽屉柜和一只水罐。"""
    goods = [("ore_bauxite", 2048)] * piles + [("lye", 1024), ("coke", 1024)]
    for n, (item, count) in enumerate(goods):
        hall.feed("west", top + 4 * n, item, count)
    hall.pour("west", top + 4 * len(goods), "water", SUPPLY)


def alum_hall(s):
    """大铝厂房：从北到南是溶出分解、焙烧、八台电解槽、铸锭轧板挤杆。"""
    xs, zs = (-44, 44), (-70, -10)
    s.hall(xs, zs, 16, accent=BLUE, bay=11, bands=())
    hall = Hall(s, "alum_hall", xs, zs, 17, TERMINAL)
    show_windows(s, xs, zs[1], (2, 9), 11)
    s.trusses(xs, zs, 15, 11)
    for z in (-64, -47, -34, -20):
        s.lights(xs, (z - 3, z + 3), 14, step=(9, 7))
        s.box((xs[0] + 6, xs[1] - 6), 17, z, "glass")
    rows(hall, KIND, -39, -55, ([LOAD, DIGEST, DIGEST], [PRECIPITATE, PRECIPITATE]))
    rows(hall, KIND, -39, -43, ([CALCINE, CALCINE],))
    rows(hall, KIND, -39, -29, ([CELL] * 4, [CELL] * 4))
    rows(hall, KIND, -39, -18, ([CAST, CAST], [LOAD, MILL, MILL], [PRESS, PRESS]))
    supply(hall, -62, 3)
    hall.ship("east", -30)
    return hall.finish(door=-3)


def alum_shop(s):
    """铝车间：每道工序一台，电解槽四台。"""
    xs, zs = (64, 112), (-58, -10)
    s.hall(xs, zs, 16, accent=BLUE, bay=9, bands=((12, 13),))
    hall = Hall(s, "alum_shop", xs, zs, 17, TERMINAL)
    show_windows(s, xs, zs[1], (2, 7), 9)
    s.trusses(xs, zs, 15, 9)
    s.lights(xs, zs, 14, step=(9, 9))
    rows(hall, KIND, 68, -46, ([LOAD, DIGEST], [PRECIPITATE], [CALCINE]))
    rows(hall, KIND, 68, -32, ([CELL] * 4, [PRESS]))
    rows(hall, KIND, 68, -19, ([CAST], [LOAD, MILL]))
    supply(hall, -52, 1)
    hall.ship("east", -28)
    return hall.finish(door=93)


# 车间在前：成品柜记最后一栋的。
HALLS = (alum_shop, alum_hall)
