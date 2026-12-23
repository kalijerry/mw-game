"""火箭厂区的厂外部分：转运坞、运箭道、发射台和塔架是真的；避雷塔、贮罐场、控制中心的楼、火箭广场和看台只是造型。由 gen_campus_rocket.py 调用。"""
import math

from campus_car_yard import DARK, LAMP, PAVE, WHITE
from campus_hall import CABLE, PIPE
from campus_rocket_halls import BAY, LINE

RAIL, WALK, RED = "catwalk_rail_steel", "catwalk_steel", "dye_red"
# 转运坞和发射台的中心。
DOCK, PAD = 58, 165


def run(s, points):
    """按折线铺一段物品管，返回经过的格子。"""
    path = [points[0]]
    for a, b in zip(points, points[1:]):
        n = max(abs(q - p) for p, q in zip(a, b))
        path += [tuple(p + (q - p) * i // n for p, q in zip(a, b)) for i in range(1, n + 1)]
    for at in path:
        s.put(*at, PIPE)
    return path


def crawlerway(s):
    """转运坞、两条碎石带的运箭道，和坞两头的管：火箭进坞，带回来的东西回厂房或进柜。"""
    z = LINE
    s.box((BAY[1] + 1, PAD - 8), 0, (z - 8, z + 8), PAVE)
    for d in (-3, 2):
        s.box((BAY[1] + 1, PAD - 8), 0, (z + d - 1, z + d + 2), "gravel")
    for x in range(70, PAD - 8, 12):
        for d in (-7, 7):
            s.put(x, 1, z + d, LAMP)
    s.stand("crawler_dock_t6:west", DOCK - 8, 1, z)
    out = run(s, [(BAY[1] + 1, 1, -50), (56, 1, -50), (56, 1, z - 7)])
    s.arrows.append((out[0], out[1]))
    # 回程：助推级回厂房翻修，厂房不收的进柜。
    back = run(s, [(56, 1, z + 7), (56, 1, -28), (BAY[1] + 1, 1, -28)])
    s.arrows.append((back[0], back[1]))
    run(s, [(57, 1, -28), (62, 1, -28)]), s.put(63, 1, -28, "drawer_4")


def pad(s):
    """发射台、塔架和导焰槽，三座避雷塔围着，西南角空着给看台。"""
    z = LINE
    s.box((PAD - 30, PAD + 30), 0, (z - 30, z + 34), PAVE)
    s.stand("launch_pad_t6:south", PAD, 1, z + 7), s.stand("launch_tower_t6:south", PAD - 3, 1, z - 8)
    s.box((PAD - 4, PAD + 4), (-5, 0), (z + 8, z + 26), "concrete"), s.box((PAD - 3, PAD + 3), (-4, 0), (z + 8, z + 25), "air")
    for n in range(4):
        s.box((PAD - 3, PAD + 3), -4 + n, (z + 22 + n, z + 25), "concrete")
    for x in (PAD - 5, PAD + 5):
        s.box(x, 1, (z + 8, z + 26), RAIL)
    for sx, sz in ((-1, -1), (1, -1), (1, 1)):
        mast(s, PAD + 25 * sx, z + 1 + 25 * sz)


def mast(s, x, z, h=52):
    """一座避雷塔：细长的桁架杆，下半截四条斜撑腿，两道红箍，顶上一根针和航标灯。"""
    s.box((x - 3, x + 3), 1, (z - 3, z + 3), PAVE), s.box(x, (1, h), z, "plant_truss")
    for dx, dz in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
        s.beam((x + 3 * dx, 2, z + 3 * dz), (x + dx, 22, z + dz), WHITE)
    for y in (22, h - 14, h - 1):
        s.box((x - 1, x + 1), y, (z - 1, z + 1), RED)
    s.box(x, (h, h + 8), z, "fence_steel"), s.put(x, h + 9, z, "vault_lamp_lit")


def farm(s, hall):
    """推进剂贮罐场：液氢、液氧两只大球罐，一排立罐，放空火炬，和一座高架水塔。"""
    s.box((60, 146), 0, (-124, -68), PAVE)
    for n, (cx, tint) in enumerate(((74, RED), (98, "dye_blue"))):
        for a in range(0, 360, 45):
            s.box(round(cx + 8 * math.cos(math.radians(a))), (1, 11), round(-82 + 8 * math.sin(math.radians(a))), "plant_column")
        s.sphere(cx, 14, -82, 10, WHITE, tint), s.ring(cx, -82, 11, 14, WALK), s.box(cx, (25, 27), -82, "metal_block")
    for n in range(5):
        s.tank(72 + 13 * n, -110, 4, 16, WHITE, ("dye_blue", RED)[n % 2])
    s.pipe_rack((62, -96), (146, -96), 7, (RED, "dye_blue", "metal_block", None, "metal_block", None), 4)
    # 推进剂罐：从站里直接送到发射台西沿。
    z = LINE - 6
    pipe = run(s, [(hall.xs[1] + 1, 1, -74), (149, 1, -74), (149, 1, z), (PAD - 8, 1, z)])
    s.arrows.append((pipe[0], pipe[1]))
    # 水塔：点火前几秒全部放到台下。
    x, z = 196, -86
    for a in range(0, 360, 60):
        s.box(round(x + 6 * math.cos(math.radians(a))), (1, 26), round(z + 6 * math.sin(math.radians(a))), "plant_column")
    s.box(x, (1, 26), z, "metal_block"), s.sphere(x, 33, z, 9, WHITE, "dye_blue")


def control(s):
    """发射控制中心：面朝发射台的整面玻璃，里面一排真的控制台，屋顶一只大天线。"""
    (x0, x1), (z0, z1), h = (84, 112), (-26, -8), 12
    s.box((x0, x1), 0, (z0, z1), "cleanroom_panel"), s.box((x0, x1), (1, h), (z0, z1), WHITE), s.box((x0 + 1, x1 - 1), (1, h - 1), (z0 + 1, z1 - 1), "air")
    s.box(x1, (2, h - 2), (z0 + 2, z1 - 2), "plant_glass"), s.box((x0 + 3, x1 - 3), (6, h - 2), z0, "plant_glass"), s.box((x0 + 3, x1 - 3), (3, 8), z1, "plant_glass")
    s.box((x0 - 1, x1 + 2), h + 1, (z0 - 1, z1 + 1), DARK), s.box((x0, x1), h + 2, (z0, z1), "plant_roof"), s.box((x0, x1), h, z1 + 1, "dye_blue")
    s.door(x0 + 12, z1, 4, 4)
    for x in range(x0 + 4, x1 - 3, 6):
        s.box((x, x + 2), h - 1, (z0 + 3, z1 - 3), "vault_panel_lit_bright")
    # 控制台背靠北窗，电缆埋在地板下。
    x, z = 98, z0 + 6
    s.stand("launch_desk_t6:south", x, 1, z)
    s.put(x, 0, z, "cable_t6")
    for at in ((x + 1, 0, z), (x - 1, 0, z), (x, 0, z + 1), (x, 0, z - 1)):
        s.put(*at, "creative_source")
    s.box((x + 5, x + 9), (1, 1), (z + 2, z + 3), DARK), s.box((x - 9, x - 5), (1, 1), (z + 2, z + 3), DARK)
    # 碟形天线，仰着朝东。
    cx, cz = x0 + 7, z0 + 9
    s.box((cx - 1, cx + 1), (h + 3, h + 8), (cz - 1, cz + 1), "metal_block")
    for a in range(-7, 8):
        for b in range(-7, 8):
            r = math.hypot(a, b)
            if r <= 7.3:
                s.put(cx + round(r * r / 14 - a * .5) + 1, h + 12 + a, cz + b, RED if r > 6.5 else WHITE)
    s.beam((cx + 2, h + 12, cz), (cx + 7, h + 14, cz), "fence_steel")


def statue(s, x, z, r, h, body, band, fins=True):
    """火箭广场上的一枚老火箭：方块搭的实心箭身，分级处一道色带，底下四片尾翼。"""
    s.disc(x, z, r + 3, 1, DARK), s.ring(x, z, r + 3, 1, WHITE)
    s.disc(x, z, r, (2, h), body)
    for y in (5, h // 2, h - 3):
        s.disc(x, z, r, (y, y + 1), band)
    for n in range(2 * r + 3):
        s.disc(x, z, max(0, r - .5 * n), h + 1 + n, band if n % 3 == 2 else body)
    if fins:
        for n in range(5):
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                for d in range(5 - n):
                    s.put(x + dx * (r + 1 + d), 2 + n, z + dz * (r + 1 + d), band)


def garden(s):
    """火箭广场：五枚退役火箭立在水池边，由矮到高。"""
    s.box((-64, 40), 0, (12, 52), PAVE), s.box((-52, 28), 0, (40, 47), "water")
    for x, r, h, body, band in ((-54, 1, 11, WHITE, RED), (-38, 2, 17, "dye_yellow", DARK), (-20, 2, 24, WHITE, "dye_blue"), (0, 3, 30, WHITE, RED), (24, 3, 38, "metal_block", "dye_orange")):
        statue(s, x, 28, r, h, body, band)
    for x in range(-60, 40, 12):
        s.lamp(x, 14), s.tree(x + 5, 51, 5)


def stands(s):
    """看台：六级台阶朝着发射台，前面一块倒计时大屏。"""
    for n in range(6):
        s.box((112 - 2 * n, 113 - 2 * n), (1, 1 + n), (12, 46), WHITE), s.box(112 - 2 * n, 2 + n, (12, 46), "dye_blue")
    s.box((138, 139), (1, 12), (34, 52), DARK), s.box(137, (4, 11), (35, 51), DARK)
    digits = ("111101101101111", "010110010010111")
    for rows, z in zip(digits, (45, 39)):
        for n, on in enumerate(rows):
            if on == "1":
                s.put(137, 10 - n // 3, z - n % 3, LAMP)
