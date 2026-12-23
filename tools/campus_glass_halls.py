"""玻璃厂区的两栋厂房：浮法线的大厂房和起步用的小窑车间。两栋都通电上料，进场就在生产。"""
from campus_alum_halls import rows
from campus_car_halls import show_windows
from campus_car_yard import BLUE
from campus_hall import Hall, stations

KIND = stations("glass")
KILN, POT = "glass_soda_kiln_t3", "glass_pot_kiln_t3"
BATCH, MELT, BATH, LEHR, CUT, TEMPER, POLISH = (
    f"glass_{k}_t4" for k in ("batcher", "melter", "float_bath", "lehr", "cutter", "temperer", "polisher")
)
LOAD = "plant_loader"
TERMINAL = "plant_terminal_glass"


def supply(hall, top, piles):
    """西墙供料：细沙、石灰岩、煤的抽屉柜，各 `piles` 只。"""
    goods = [(k, 2048) for k in ("sand", "limestone", "coal") for _ in range(piles)]
    for n, (item, count) in enumerate(goods):
        hall.feed("west", top + 4 * n, item, count)


def glass_hall(s):
    """大玻璃厂房：从北到南是烧碱配料熔化、锡槽、退火窑、切割、钢化和研磨。"""
    xs, zs = (-44, 44), (-74, -10)
    s.hall(xs, zs, 16, accent=BLUE, bay=11, bands=())
    hall = Hall(s, "glass_hall", xs, zs, 17, TERMINAL)
    show_windows(s, xs, zs[1], (2, 9), 11)
    s.trusses(xs, zs, 15, 11)
    for z in (-68, -54, -43, -32, -21):
        s.lights(xs, (z - 3, z + 3), 14, step=(9, 7))
        s.box((xs[0] + 6, xs[1] - 6), 17, z, "glass")
    rows(hall, KIND, -39, -62, ([LOAD, KILN, KILN], [LOAD, BATCH, BATCH], [MELT, MELT], [MELT, MELT]))
    rows(hall, KIND, -39, -49, ([BATH, BATH], [BATH, BATH]))
    rows(hall, KIND, -39, -38, ([LEHR, LEHR], [LEHR, LEHR]))
    rows(hall, KIND, -39, -27, ([LOAD, CUT, CUT], [LOAD, CUT, CUT]))
    rows(hall, KIND, -39, -16, ([LOAD, TEMPER, TEMPER], [LOAD, TEMPER, TEMPER], [POLISH, POLISH]))
    supply(hall, -68, 3)
    hall.ship("east", -30)
    return hall.finish(door=-3)


def glass_shop(s):
    """小窑车间：一座纯碱窑配三座熔窑。"""
    xs, zs = (62, 98), (-44, -10)
    s.hall(xs, zs, 12, accent=BLUE, bay=9, bands=((9, 10),))
    hall = Hall(s, "glass_shop", xs, zs, 13, TERMINAL)
    show_windows(s, xs, zs[1], (2, 6), 9)
    s.trusses(xs, zs, 11, 9)
    s.lights(xs, zs, 10, step=(9, 9))
    rows(hall, KIND, 66, -32, ([LOAD, KILN],))
    rows(hall, KIND, 66, -19, ([LOAD, POT, POT, POT],))
    supply(hall, -40, 1)
    hall.ship("east", -22)
    return hall.finish(door=82)


# 车间在前：成品柜记最后一栋的。
HALLS = (glass_shop, glass_hall)
