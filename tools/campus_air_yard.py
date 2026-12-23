"""飞机厂区的厂外部分：跑道、滑行道和停机坪、塔台、两座敞口机库、油罐、办公楼；由 gen_campus_air.py 调用。

跑道和停机坪只用天然石料铺：别的方块会被当成停在上面的飞机的一部分，飞机就开不走。
"""
from campus_air_halls import vault
from campus_car_yard import BLUE, DARK, LAMP, PAVE, WHITE

RED, YELLOW, GLASS = "dye_red", "dye_yellow", "glass"
ASPHALT, SLAB, PAINT = "cooled_basalt", "stone", "limestone"
# 跑道南北向：飞机图纸机头朝北，停在南头直接起飞。
RUNWAY_X, RUNWAY_HALF, RUNWAY = 104, 9, (-190, 60)
APRON = ((30, 72), (-68, 34))


def runway(s):
    """跑道：中线、两头的斑马线、边灯和进近灯。"""
    (z0, z1), x, h = RUNWAY, RUNWAY_X, RUNWAY_HALF
    s.box((x - h - 3, x + h + 3), 0, (z0 - 3, z1 + 3), SLAB), s.box((x - h, x + h), 0, RUNWAY, ASPHALT)
    for z in range(z0 + 24, z1 - 24, 12):
        s.box(x, 0, (z, z + 6), PAINT)
    for z in (z0 + 3, z1 - 12):
        for d in range(-h + 1, h, 3):
            s.box((x + d, x + d + 1), 0, (z, z + 9), PAINT)
    # 灯立在翼尖扫不到的地方。
    for z in range(z0, z1 + 1, 10):
        for d in (-h - 3, h + 3):
            s.put(x + d, 0, z, LAMP)
    for n in range(1, 6):
        for d in range(-6, 7, 3):
            s.put(x + d, 0, z1 + 4 + 5 * n, LAMP), s.put(x + d, 0, z0 - 4 - 5 * n, LAMP)


def apron(s):
    """停机坪和通跑道的滑行道，黄线引到每个机位；停着的飞机都是真的。"""
    xs, zs = APRON
    s.box(xs, 0, zs, SLAB)
    s.box((xs[1], RUNWAY_X - RUNWAY_HALF), 0, (14, 34), SLAB), s.box((xs[1], RUNWAY_X - RUNWAY_HALF), 0, (-66, -50), SLAB)
    s.box((51, RUNWAY_X), 0, 24, "sandstone"), s.box(51, 0, (zs[0] + 4, 24), "sandstone")
    for z in (-56, -32, -8):
        s.box((36, 66), 0, z + 11, "sandstone")
    for at in ((51, 1, -54), (51, 1, -30), (51, 1, -4), (RUNWAY_X, 1, 40)):
        s.stand("plane", *at)
    for z in range(zs[0], zs[1] + 1, 20):
        s.lamp(xs[0] - 2, z, 14)


def tower(s):
    """塔台：细高的筒身，顶上一圈外倾的玻璃，旋转天线立在屋顶。"""
    x, z, h = 84, -10, 30
    s.box((x - 8, x + 8), (1, 5), (z - 7, z + 7), WHITE), s.box((x - 8, x + 8), (3, 4), z + 7, GLASS), s.box((x - 8, x + 8), 6, (z - 7, z + 7), DARK)
    s.ring(x, z, 4, (1, h), WHITE)
    for y in range(9, h - 2, 5):
        s.ring(x, z, 4, y, BLUE)
    s.disc(x, z, 7, h, DARK)
    for n in range(4):
        s.ring(x, z, 6 + n // 2, h + 1 + n, GLASS)
    s.disc(x, z, 9, h + 5, WHITE), s.ring(x, z, 9, h + 5, RED), s.ring(x, z, 4, h + 4, LAMP)
    s.box(x, (h + 6, h + 11), z, "fence_steel"), s.box((x - 4, x + 4), (h + 9, h + 11), z + 1, RED), s.put(x, h + 12, z, LAMP)


def hangars(s):
    """两座敞口的小拱顶机库，机头朝北，各停一架。"""
    for x, tone in ((-46, BLUE), (-14, YELLOW)):
        xs, zs = (x - 13, x + 13), (18, 42)
        vault(s, xs, zs, 8, 6, tone, floor=SLAB, ends=False)
        s.box((x - 12, x + 12), (1, 8), zs[1], "plant_wall")
        for i in range(x - 12, x + 13):
            for y in range(9, 14):
                if s.cells.get((i, y, zs[1])) == "air":
                    s.put(i, y, zs[1], GLASS)
        s.lights(xs, zs, 8, LAMP, (9, 9)), s.stand("plane", x, 1, 30)


def fuel(s):
    """油罐区：三只白罐围在矮堤里。"""
    s.box((8, 28), 1, (44, 62), PAVE), s.box((9, 27), 1, (45, 61), "air")
    for x, z in ((14, 50), (22, 50), (18, 57)):
        s.tank(x, z, 3, 9, WHITE, RED)


def office(s):
    """设计楼：玻璃幕墙，门口两排树。"""
    xs, zs = (-150, -110), (18, 42)
    s.hall(xs, zs, 19, wall=WHITE, accent=BLUE, bay=8, bands=((2, 4), (7, 9), (12, 14), (17, 18)), glass=GLASS)
    for y in (5, 10, 15):
        s.box((xs[0] + 1, xs[1] - 1), y, (zs[0] + 1, zs[1] - 1), PAVE), s.lights(xs, zs, y - 1, LAMP, (9, 9))
    s.door(-132, zs[0], 4, 4)
    for x in range(-152, -64, 9):
        s.tree(x, 12, 5, "leaves"), s.tree(x, 48, 6, "leaves")
