"""火箭厂区的厂房：连着高塔的火箭厂房、起步用的探空火箭车间和推进剂站。三栋都能开工，前两栋各导出一张一键图纸。"""
from campus_car_halls import show_windows
from campus_car_yard import BLUE
from campus_display_halls import strips
from campus_hall import Hall, stations

KIND = stations("rocket")
WELD, ENGINE, TEST, STAGE, SOUND, SAT, STACK, RACK = (f"rk_{k}_t6" for k in ("tank_welder", "engine_bench", "test_stand", "stage_line", "sounding_bench", "sat_bench", "stack_tower", "propellant_rack"))
PRINT, BOOST, REFIT, STACK_FAST = (f"rk_{k}_t7" for k in ("tank_printer", "booster_line", "refurb", "stack_tower"))
LOAD = "plant_loader"
TERMINAL = "plant_terminal_rocket"
# 罐里灌的量够样板连着跑一个多小时。
SUPPLY = 2_000_000
# 洁净度要稳过 60。
CELLS_PER_FILTER = 3000
# 转运坞、运箭道和发射台排在这一条线上。
LINE = -39
# 高塔的西墙、东墙和净高。
BAY, HIGH = (8, 46), 36


def bay_front(s, x, z):
    """高塔东墙的大门：一人宽的边框里六段卷帘，一直开到塔顶。"""
    s.box(x, (1, HIGH - 3), (z - 8, z + 8), "plant_column")
    for n in range(6):
        s.box(x, (1 + 5 * n, 4 + 5 * n), (z - 6, z + 6), "plant_siding"), s.box(x, 5 + 5 * n, (z - 6, z + 6), "plant_window_band")


def rocket_hall(s):
    """火箭厂房：西边矮的是造箱、装发动机、试车和对接，东边 36 米高的塔里两座总装塔立着装箭。"""
    low, zs = (-72, BAY[0]), (-66, -12)
    s.hall(low, zs, 14, accent=BLUE, bay=16, bands=(), floor="cleanroom_panel")
    s.hall(BAY, zs, HIGH, accent=BLUE, bay=19, bands=((22, 23), (30, 31)), floor="cleanroom_panel")
    # 两栋打通：拆掉高塔西墙的下半截和墙外那排柱子。
    s.box(BAY[0], (1, 13), (zs[0] + 2, zs[1] - 2), "air"), s.box(BAY[0] - 1, (1, 14), (zs[0] + 1, zs[1] - 1), "air")
    s.box(BAY[0] - 1, 15, (zs[0] + 1, zs[1] - 1), "plant_roof")
    hall = Hall(s, "rocket_hall", (low[0], BAY[1]), zs, HIGH + 1, TERMINAL)
    show_windows(s, low, zs[1], (2, 9), 16)
    s.trusses(low, zs, 13, 16)
    for z in (-62, -46, -31, -15):
        strips(s, low, z, 11, 15)
    for z in (-60, -50, -26, -16):
        strips(s, BAY, z, HIGH - 3, HIGH + 1)
    # 塔里两边墙上的灯柱，照亮箭身。
    for x in (BAY[0] + 2, BAY[1] - 2):
        for z in (-56, -22):
            s.box(x, (1, HIGH - 4), z, "plant_truss")
            for y in range(6, HIGH - 5, 7):
                s.box(x, (y, y + 2), z, "vault_panel_lit_bright")
    bay_front(s, BAY[1], LINE)
    hall.row([LOAD, WELD, WELD], -67, -50, KIND), hall.row([LOAD, ENGINE, ENGINE, TEST, TEST], -37, -50, KIND)
    hall.row([LOAD, STAGE], -67, -35, KIND), hall.row([LOAD, SAT, SAT], -33, -35, KIND)
    hall.row([LOAD, PRINT, BOOST], -67, -20, KIND), hall.row([LOAD, REFIT], -31, -20, KIND)
    hall.row([LOAD, STACK, STACK_FAST], 13, -34, KIND)
    goods = [("plate_aluminum", 2048), ("plate_titanium", 2048), ("copper_plate", 2048), ("ic_g3", 1024), ("plate_steel", 1024), ("pv_cell_fine", 2048),
             ("battery_pack_t2", 512), ("powder_aluminum", 2048), ("powder_carbon", 1024), ("gear_titanium", 1024)]
    for n, (item, count) in enumerate(goods):
        hall.feed("west", -63 + 4 * n, item, count)
    for n, fluid in enumerate(("fuel_oil", "oxygen", "solvent")):
        hall.pour("west", -23 + 4 * n, fluid, SUPPLY)
    hall.used |= {("east", -50), ("east", -28)}
    s.put(BAY[1], 1, -50, "port_item_out"), s.put(BAY[1], 1, -28, "port_item_in")
    return hall.finish(door=-8, per_filter=CELLS_PER_FILTER)


def rocket_shop(s):
    """探空火箭车间：从贮箱到整箭各一台，自己灌推进剂。"""
    xs, zs = (-136, -100), (-46, -12)
    s.hall(xs, zs, 13, accent="dye_red", bay=9, bands=((10, 11),), floor="cleanroom_panel")
    hall = Hall(s, "rocket_shop", xs, zs, 14, TERMINAL)
    show_windows(s, xs, zs[1], (2, 7), 9)
    s.trusses(xs, zs, 12, 9)
    for z in (-43, -26, -15):
        strips(s, xs, z, 11, 14)
    hall.row([LOAD, WELD, ENGINE, TEST], -133, -31, KIND)
    hall.row([LOAD, SOUND, RACK], -133, -19, KIND)
    for z, (item, count) in zip((-43, -39, -35, -31), (("plate_aluminum", 1024), ("plate_titanium", 1024), ("copper_plate", 1024), ("ic_g3", 512))):
        hall.feed("west", z, item, count)
    for n, fluid in enumerate(("fuel_oil", "oxygen", "hydrogen")):
        hall.pour("west", -27 + 4 * n, fluid, SUPPLY)
    hall.ship("east", -20)
    return hall.finish(door=-113, per_filter=CELLS_PER_FILTER)


def fuel_hall(s):
    """推进剂站：离厂房远远的，四台灌装架把氢和氧灌进罐，一条管直接送到发射台。"""
    xs, zs = (112, 142), (-88, -70)
    s.hall(xs, zs, 11, accent="dye_yellow", bay=10, bands=((5, 7),), floor="concrete")
    hall = Hall(s, "rocket_fuel", xs, zs, 12, TERMINAL)
    strips(s, xs, -82, 9, 12), strips(s, xs, -74, 9, 12)
    hall.row([RACK] * 4, 115, -77, KIND)
    hall.pour("west", -84, "hydrogen", SUPPLY), hall.pour("west", -80, "oxygen", SUPPLY)
    hall.used.add(("east", -74))
    s.put(xs[1], 1, -74, "port_item_out")
    return hall.finish(door=124, per_filter=CELLS_PER_FILTER)


HALLS = (rocket_shop, rocket_hall)
