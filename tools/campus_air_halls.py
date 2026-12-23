"""飞机厂区的两栋拱顶机库：铆接和复合材料两条路都有的飞机厂房，和起步用的飞机车间。两栋都能开工，也各导出一张一键图纸。"""
import math

from campus_car_halls import show_windows
from campus_car_yard import BLUE, LAMP
from campus_hall import Hall, stations

# 大工位的造型写在另一个主题里。
KIND = stations("air", "airframe")
STRETCH, RIVET, WING, TAIL, PROP, GYRO, PAINT, JOIN, FINAL, TEST = (
    f"air_{k}_t4" for k in ("stretcher", "riveter", "wing_jig", "tail_jig", "prop_mill", "gyro_bench", "sprayer", "joiner", "final", "test_stand"))
CARBON, LAYUP, OVEN = (f"air_{k}_t5" for k in ("carbonizer", "layup", "autoclave"))
LOAD = "plant_loader"
TERMINAL = "plant_terminal_air"
WALL, ROOF, COLUMN, TRUSS, GLASS = "plant_wall", "plant_roof", "plant_column", "plant_truss", "glass"
# 喷漆只要排风，不要求洁净，过滤单元装一台意思一下就够。
CELLS_PER_FILTER = 100_000


def arch(xs, spring, rise):
    """每一列屋顶的高度：墙头 `spring` 高，正中再高 `rise`。"""
    middle, half = (xs[0] + xs[1]) / 2, (xs[1] - xs[0]) / 2
    return {x: spring + round(rise * math.sqrt(max(0, 1 - ((x - middle) / half) ** 2))) for x in range(xs[0], xs[1] + 1)}


def vault(s, xs, zs, spring, rise, accent, bay=10, floor="cleanroom_panel", ends=True):
    """拱顶机库的外壳：弧形屋面、天窗带、一道道拱肋，山墙上半截是扇形大窗；`ends` 为假时两头敞开。返回最高一格。"""
    (x0, x1), (z0, z1) = xs, zs
    height, top = arch(xs, spring, rise), spring + rise
    s.box(xs, 0, zs, floor)
    for x, y in height.items():
        s.box(x, (1, y), zs, "air")
    for x, y in height.items():
        beside = [height[n] for n in (x - 1, x + 1) if n in height]
        low = min([y, *(n + 1 for n in beside)])
        steep = y - low > 1
        for z in range(z0, z1 + 1):
            lit = not steep and x0 + 8 < x < x1 - 8 and (z - z0) % bay in (4, 5, 6) and z0 + 3 < z < z1 - 3 and (x - x0) % 9 not in (0, 1)
            s.box(x, (low, y), z, GLASS if lit else ROOF)
        for z in range(z0 + bay, z1 - 2, bay):
            s.box(x, (max(1, low - 2), low - 1), z, TRUSS)
        for z in (z0, z1):
            if ends:
                _gable(s, x, y, z, xs, spring, bay)
            s.box(x, (low, y), z, accent)
    for x in xs:
        s.box(x, 1, zs, "concrete"), s.box(x, (2, spring), zs, WALL), s.box(x, (spring - 4, spring - 2), (z0 + 1, z1 - 1), "plant_window_band")
    for z in [*range(z0, z1, bay), z1]:
        s.box(x0 - 1, (1, spring), z, COLUMN), s.box(x1 + 1, (1, spring), z, COLUMN)
    return top


def _gable(s, x, y, z, xs, spring, bay):
    """山墙的一列：下面是墙，墙头以上是带竖梃的玻璃。"""
    s.box(x, 1, z, "concrete"), s.box(x, (2, y), z, WALL)
    if y > spring + 2:
        s.box(x, (spring + 1, y - 1), z, COLUMN if (x - xs[0]) % 6 == 0 else GLASS)
    if (x - xs[0]) % bay == 0:
        for out in (z - 1, z + 1):
            if s.cells.get((x, 0, out)) != "cleanroom_panel":
                s.box(x, (1, spring), out, COLUMN)


def hang(s, xs, z, y):
    """一条通长灯带，吊杆一直接到拱顶。"""
    for x in range(xs[0] + 5, xs[1] - 6, 9):
        s.box((x, x + 5), y, z, LAMP)
        up = y + 1
        while s.cells[(x, up, z)] == "air":
            s.put(x, up, z, "fence_steel")
            up += 1


def supplies(hall, side, first, goods, step=4):
    """一面墙上一排进料口，从 `first` 往南每隔 `step` 格一个。"""
    for i, (item, count) in enumerate(goods):
        hall.feed(side, first + step * i, item, count)


def air_hall(s):
    """飞机厂房：北排拉蒙皮、铆机身、做机翼和小件，中排是碳纤维筒身和两座对接台，南排两个总装机位和试车台。"""
    xs, zs = (-66, 22), (-68, -12)
    top = vault(s, xs, zs, 14, 12, BLUE)
    hall = Hall(s, "air_hall", xs, zs, top + 1, TERMINAL)
    show_windows(s, xs, zs[1], (2, 12))
    for z in (-53, -39, -28, -14):
        hang(s, xs, z, 13)
    east = hall.row([STRETCH, RIVET, LOAD], -63, -58, KIND)
    east = hall.row([WING, WING], east + 3, -58, KIND)
    east = hall.row([TAIL, PROP, GYRO], east + 3, -58, KIND, (0, 2))
    hall.row([PAINT], east + 3, -58, KIND)
    east = hall.row([CARBON, LAYUP, LOAD, OVEN], -63, -44, KIND)
    hall.row([JOIN, LOAD, JOIN], east + 6, -44, KIND)
    east = hall.row([FINAL, LOAD, FINAL], -61, -20, KIND)
    hall.row([TEST], east + 7, -20, KIND)
    supplies(hall, "west", -64, (("plate_aluminum", 2048), ("rod_aluminum", 1024), ("paint_white", 256), ("gear_aluminum", 256), ("circuit", 256), ("copper_plate", 256),
                                 ("plate_plastic", 1024), ("resin", 512), ("glass", 64), ("vehicle_core", 64), ("vehicle_engine", 256), ("vehicle_wheel", 192)))
    hall.ship("east", -20)
    return hall.finish(door=14, per_filter=CELLS_PER_FILTER)


def air_shop(s):
    """飞机车间：每种大工位一个；尾舵、螺旋桨、陀螺仪用手工做好的送进来。"""
    xs, zs = (-156, -84), (-58, -12)
    top = vault(s, xs, zs, 12, 9, "dye_yellow")
    hall = Hall(s, "air_shop", xs, zs, top + 1, TERMINAL)
    show_windows(s, xs, zs[1], (2, 10))
    for z in (-44, -32, -14):
        hang(s, xs, z, 11)
    east = hall.row([STRETCH, RIVET, LOAD, WING], -153, -48, KIND)
    hall.row([PAINT], east + 4, -48, KIND)
    east = hall.row([JOIN, LOAD, FINAL], -153, -20, KIND)
    hall.row([TEST], east + 4, -20, KIND)
    supplies(hall, "west", -52, (("plate_aluminum", 1024), ("rod_aluminum", 512), ("paint_white", 64), ("glass", 16), ("vehicle_core", 16), ("vehicle_engine", 64), ("vehicle_wheel", 48)))
    supplies(hall, "east", -52, (("vehicle_fin", 96), ("vehicle_propeller", 16), ("vehicle_gyro", 16)))
    hall.ship("east", -20)
    return hall.finish(door=-94, per_filter=CELLS_PER_FILTER)


HALLS = (air_shop, air_hall)
