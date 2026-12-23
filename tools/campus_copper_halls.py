"""铜厂区的两栋厂房：整排电解槽的大铜厂房和起步用的铜车间。两栋都通电上料，进场就在生产。"""
from campus_alum_halls import SUPPLY, rows
from campus_car_halls import show_windows
from campus_car_yard import DARK
from campus_hall import Hall, stations

KIND = stations("copper")
SHAFT, SETTLE, CONVERT, ANODE, WHEEL, CELL, ROD, WIRE, PLATE, FOIL, BUS = (
    f"copper_{k}_t4"
    for k in ("flash_shaft", "flash_settler", "converter", "anode_furnace", "anode_wheel", "cell",
              "rod_caster", "wire_mill", "plate_mill", "foil_drum", "busbar_press")
)
LOAD = "plant_loader"
TERMINAL = "plant_terminal_copper"
# 熔炼烟气和电解酸雾重，一台排风扇管的格子比别的厂少。
CELLS_PER_FAN = 3000


def supply(hall, top, piles):
    """西墙供料：铜矿、细沙、煤的抽屉柜，氧气罐和水罐。"""
    goods = [("copper_ore", 2048)] * piles + [("sand", 1024), ("coal", 1024)]
    for n, (item, count) in enumerate(goods):
        hall.feed("west", top + 4 * n, item, count)
    for n, fluid in enumerate(("oxygen", "water")):
        hall.pour("west", top + 4 * (len(goods) + n), fluid, SUPPLY)


def copper_hall(s):
    """大铜厂房：从北到南是熔炼、吹炼精炼浇板、二十四个电解槽、连铸和轧制。"""
    xs, zs = (-46, 46), (-90, -10)
    s.hall(xs, zs, 16, accent=DARK, bay=11, bands=())
    hall = Hall(s, "copper_hall", xs, zs, 17, TERMINAL)
    show_windows(s, xs, zs[1], (2, 9), 11)
    s.trusses(xs, zs, 15, 11)
    for z in (-83, -69, -56, -36, -22):
        s.lights(xs, (z - 3, z + 3), 14, step=(9, 7))
        s.box((xs[0] + 6, xs[1] - 6), 17, z, "glass")
    rows(hall, KIND, -41, -78, ([LOAD, SHAFT, SHAFT], [SETTLE, SETTLE]))
    rows(hall, KIND, -41, -65, ([CONVERT, CONVERT], [ANODE, ANODE], [LOAD, WHEEL, WHEEL]))
    for z in (-52, -42):
        rows(hall, KIND, -36, z, ([CELL] * 4, [CELL] * 4, [CELL] * 4), gap=8)
    rows(hall, KIND, -41, -30, ([LOAD, ROD, ROD], [WIRE, WIRE], [PLATE, PLATE]))
    rows(hall, KIND, -41, -18, ([FOIL, FOIL], [BUS, BUS]))
    supply(hall, -80, 3)
    hall.ship("east", -40), hall.ship("east", -24)
    hall.per_fan = CELLS_PER_FAN
    return hall.finish(door=-3)


def copper_shop(s):
    """铜车间：一套熔炼配十二个电解槽。"""
    xs, zs = (64, 116), (-70, -10)
    s.hall(xs, zs, 16, accent=DARK, bay=9, bands=((12, 13),))
    hall = Hall(s, "copper_shop", xs, zs, 17, TERMINAL)
    show_windows(s, xs, zs[1], (2, 7), 9)
    s.trusses(xs, zs, 15, 9)
    s.lights(xs, zs, 14, step=(9, 9))
    rows(hall, KIND, 68, -59, ([LOAD, SHAFT], [SETTLE]))
    rows(hall, KIND, 68, -47, ([CONVERT], [ANODE], [LOAD, WHEEL]))
    rows(hall, KIND, 68, -37, ([CELL] * 4, [CELL] * 4, [CELL] * 4))
    rows(hall, KIND, 68, -27, ([LOAD, ROD], [WIRE], [PLATE]))
    rows(hall, KIND, 68, -17, ([FOIL], [BUS]))
    supply(hall, -60, 1)
    hall.ship("east", -34), hall.ship("east", -22)
    hall.per_fan = CELLS_PER_FAN
    return hall.finish(door=95)


# 车间在前：成品柜记最后一栋的。
HALLS = (copper_shop, copper_hall)
