"""机器人厂区的两栋厂房：两条工艺都有的机器人厂房，和只出搬运机的起步车间。两栋都能开工，也各导出一张一键图纸。"""
from campus_car_halls import show_windows
from campus_car_yard import BLUE
from campus_display_halls import strips
from campus_hall import Hall, stations

KIND = stations("robot")
WIND, REDUCE, JOINT, HEAD, HEAD_BY_HAND, CARRY, BUILD, CAGE, COURSE = (
    f"rb_{k}_t6" for k in ("winder", "reducer_bench", "joint_line", "head_bench", "head_hand", "carrier_line", "builder_line", "carrier_cage", "builder_course"))
PRINT, DIRECT = "rb_coil_printer_t7", "rb_direct_joint_t7"
LOAD, TILE = "plant_loader", "plant_esd_floor"
TERMINAL = "plant_terminal_robot"
# 不要求洁净，过滤单元装一两台就够。
CELLS_PER_FILTER = 100_000


def tiles(s, xs, zs):
    """一条过道铺成防静电地板：导电的深色砖每三块铺两块。"""
    for x in range(xs[0], xs[1] + 1):
        for z in range(zs[0], zs[1] + 1):
            if (x + z) % 3:
                s.put(x, 0, z, TILE)


def shell(s, name, xs, zs, top, bay, aisles, more):
    """白盒子厂房：南墙整面大玻璃，天窗和灯板一排排，过道铺防静电地板；`more` 是过道以外再添的灯带。"""
    s.hall(xs, zs, top, accent=BLUE, bay=bay, bands=((top - 3, top - 2),), floor="plant_housing")
    hall = Hall(s, name, xs, zs, top + 1, TERMINAL)
    show_windows(s, xs, zs[1], (2, 9), bay)
    s.trusses(xs, zs, top - 1, bay)
    for z in aisles:
        tiles(s, (xs[0] + 2, xs[1] - 2), (z, z + 1))
    for z in (*aisles, *more):
        strips(s, xs, z, top - 2, top + 1)
    return hall


def supplies(hall, first, step, goods):
    """西墙上一排进料口，从 `first` 往南每隔 `step` 格一个。"""
    for i, (item, count) in enumerate(goods):
        hall.feed("west", first + step * i, item, count)


def robot_hall(s):
    """机器人厂房：北面绕线、减速器和印刷线圈，往南装关节和感知头，再往南总装，南窗里是悬停笼和试车道。"""
    xs, zs = (-72, 4), (-76, -12)
    hall = shell(s, "robot_hall", xs, zs, 15, 12, (-65, -52, -37, -23), (-59, -46, -31, -16))
    east = hall.row([LOAD, WIND, WIND, REDUCE, REDUCE], -67, -69, KIND)
    hall.row([PRINT, PRINT, DIRECT, LOAD, DIRECT], east + 5, -69, KIND)
    east = hall.row([JOINT, JOINT], -67, -56, KIND)
    hall.row([HEAD, LOAD, HEAD], east + 5, -56, KIND)
    east = hall.row([CARRY, LOAD, CARRY], -67, -41, KIND)
    hall.row([BUILD, LOAD, BUILD], east + 7, -41, KIND)
    east = hall.row([CAGE, CAGE], -67, -27, KIND)
    hall.row([COURSE, COURSE], east + 9, -27, KIND)
    supplies(hall, -72, 4, (("wire", 2048), ("plate_steel", 2048), ("gear_steel", 2048), ("rod_steel", 512), ("plate_aluminum", 2048), ("control_board_t5", 512), ("ic_g3", 1024),
                            ("glass", 512), ("plate_plastic", 256), ("battery_pack_t2", 512), ("copper_foil", 1024), ("resin", 256)))
    hall.ship("east", -20)
    return hall.finish(door=-37, per_filter=CELLS_PER_FILTER)


def robot_shop(s):
    """机器人车间：每种工位一个，只出搬运机；感知头用控制板手装，不等封装厂的芯片。"""
    xs, zs = (24, 60), (-46, -12)
    hall = shell(s, "robot_shop", xs, zs, 13, 9, (-35, -20), (-28, -15))
    hall.row([WIND, REDUCE, LOAD, JOINT], 29, -38, KIND)
    hall.row([HEAD_BY_HAND, LOAD, CARRY, CAGE], 31, -24, KIND)
    supplies(hall, -43, 3, (("wire", 1024), ("plate_steel", 512), ("gear_steel", 1024), ("rod_steel", 256), ("plate_aluminum", 1024), ("control_board_t5", 256),
                            ("control_board_t6", 128), ("glass", 256), ("plate_plastic", 128), ("battery_pack_t2", 256)))
    hall.ship("east", -16)
    return hall.finish(door=40, per_filter=CELLS_PER_FILTER)


HALLS = (robot_shop, robot_hall)
