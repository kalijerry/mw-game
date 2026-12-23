"""封装厂区的厂外造型：电路板一样的草地和走线、电容罐区、电阻仓库、晶振办公楼、金手指装卸场；由 gen_campus_package.py 调用。"""
from campus_package_halls import BODY, GOLD, SILVER, WHITE

COPPER = "copper_block"
# 整块板子的范围。
BOARD = ((-128, 140), (-168, 66))


def trace(s, points, wide=1):
    """嵌在地里的铜走线：按折线走，斜着的一段走 45 度；两头各一个焊盘。"""
    for (x0, z0), (x1, z1) in zip(points, points[1:]):
        n = max(abs(x1 - x0), abs(z1 - z0), 1)
        for i in range(n + 1):
            x, z = x0 + (x1 - x0) * i // n, z0 + (z1 - z0) * i // n
            s.box((x, x + wide), 0, (z, z + wide - 1), COPPER)
    for x, z in (points[0], points[-1]):
        s.disc(x, z, 2, 0, GOLD), s.put(x, 0, z, "vault_crystal_lamp")


def traces(s):
    """各栋之间的走线。"""
    for n in range(4):
        trace(s, [(-46, -72 + 12 * n), (-49 - 4 * n, -72 + 12 * n), (-52 - 4 * n, -69 + 12 * n), (-52 - 4 * n, -8)])
    for n in range(3):
        trace(s, [(45, -48 + 12 * n), (45 + 4 * n, -48 + 12 * n), (48 + 4 * n, -45 + 12 * n), (48 + 4 * n, -8)])
    for n in range(8):
        x = -26 + 7 * n
        trace(s, [(x, 8), (x, 14 + n % 4), (x + 8, 22 + n % 4), (x + 8, 40)])
    for n in range(5):
        trace(s, [(-60 + 6 * n, -108), (-60 + 6 * n, -126 - 5 * n), (-66 + 6 * n, -132 - 5 * n), (-110, -132 - 5 * n)])
    for n in range(4):
        trace(s, [(56 - 5 * n, -108), (56 - 5 * n, -134 - 6 * n), (60 - 5 * n, -138 - 6 * n), (60 - 5 * n, -162)])


def silkscreen(s, halls):
    """板上的白色丝印框：围着每栋车间画一圈，留出引脚的地方；板边一圈铜线，四角是定位孔。"""
    boxes = [(hall.xs, hall.zs, 12 if hall.name == "pack_mold_hall" else 7) for hall in halls]
    for (x0, x1), (z0, z1), gap in boxes:
        x0, x1, z0, z1 = x0 - gap, x1 + gap, z0 - gap, z1 + gap
        for xs, zs in (((x0, x1), z0), ((x0, x1), z1), (x0, (z0, z1)), (x1, (z0, z1))):
            for x in range(xs[0], xs[1] + 1) if isinstance(xs, tuple) else (xs,):
                for z in range(zs[0], zs[1] + 1) if isinstance(zs, tuple) else (zs,):
                    if s.cells.get((x, 0, z)) == "grass":
                        s.put(x, 0, z, "deco_quartz_block")
    (x0, x1), (z0, z1) = BOARD
    for xs, zs in (((x0, x1), z0), ((x0, x1), z1), (x0, (z0, z1)), (x1, (z0, z1))):
        for x in range(xs[0], xs[1] + 1) if isinstance(xs, tuple) else (xs,):
            for z in range(zs[0], zs[1] + 1) if isinstance(zs, tuple) else (zs,):
                if s.cells.get((x, 0, z)) == "grass":
                    s.put(x, 0, z, COPPER)
    for x in (x0 + 9, x1 - 9):
        for z in (z0 + 9, z1 - 9):
            s.ring(x, z, 6, 0, GOLD, 2), s.disc(x, z, 4, 0, "water")


def small_parts(s):
    """草地上的小元件：两头银、中间黑或白的长条，是一排排花坛和坐凳。"""
    for n, x in enumerate(range(-96, -44, 13)):
        part(s, x, 26, n), part(s, x, 34, n + 1)
    for n, z in enumerate(range(-150, -124, 9)):
        part(s, 96, z, n), part(s, 110, z, n + 1)


def part(s, x, z, n):
    s.box((x, x + 7), 1, (z, z + 3), (BODY, WHITE)[n % 2])
    for d in (0, 6):
        s.box((x + d, x + d + 1), 1, (z, z + 3), SILVER)
    s.box((x + 3, x + 4), 2, (z + 1, z + 2), "leaves_citrus")


def capacitors(s, x0, z0):
    """罐区：两排银色立罐，像板上的电容，黑色半圈标着负极。"""
    s.box((x0 - 3, x0 + 38), 0, (z0 - 9, z0 + 27), "concrete")
    for k in range(6):
        x, z = x0 + 5 + 14 * (k % 3), z0 + 18 * (k // 3)
        s.tank(x, z, 6, 18, SILVER, "dye_azure", SILVER)
        for i in range(-6, 7):
            for j in range(-6, -2):
                if s.cells.get((x + i, 6, z + j)) in (SILVER, "dye_azure"):
                    s.box(x + i, (3, 17), z + j, BODY)
        # 罐顶的十字压痕。
        s.box((x - 4, x + 4), 21, z, BODY), s.box(x, 21, (z - 4, z + 4), BODY)
    s.pipe_rack((x0 - 2, z0 + 7), (x0 + 38, z0 + 7), 6, ["copper_block", "dye_orange", "dye_blue"])


def resistor(s, x0, z0, bands, length=46):
    """仓库：两头鼓、中间细的长圆筒，几道色环，南面开装车口。"""
    for x in range(x0, x0 + length):
        end = x < x0 + 9 or x >= x0 + length - 9
        r = 7 if end else 6
        at = (x - x0 - 9) // 5
        key = bands[at] if not end and 0 <= at < len(bands) and (x - x0 - 9) % 5 < 3 else "dye_azure"
        for d in range(-r, r + 1):
            tall = int((r * r - d * d) ** 0.5 + 0.5)
            s.box(x, (1, 5 + tall), z0 + d, key)
    for x in (x0 - 5, x0 + length):
        s.box((x, x + 4), (5, 6), (z0 - 1, z0 + 1), SILVER)
    for x in range(x0 + 12, x0 + length - 12, 8):
        s.box((x, x + 4), (1, 4), z0 + 6, "plant_truss"), s.box((x - 1, x + 5), 5, (z0 + 6, z0 + 8), GOLD)


def crystal(s, x0, z0):
    """办公楼：两头是圆的金属壳，像一颗晶振，一圈带窗。"""
    r, length = 9, 34
    for x in range(x0 - r, x0 + length + r + 1):
        over = max(x0 - x, x - x0 - length, 0)
        half = int((r * r - over * over) ** 0.5 + 0.5)
        s.box(x, (1, 13), (z0 - half, z0 + half), "plant_wall")
        for y in (3, 4, 7, 8, 11, 12):
            for z in (z0 - half, z0 + half):
                s.put(x, y, z, "plant_window_band")
        s.box(x, 14, (z0 - half, z0 + half), SILVER)
        if half > 2:
            s.box(x, 15, (z0 - half + 2, z0 + half - 2), SILVER)
    s.box((x0 + 14, x0 + 20), (1, 4), z0 - r, "plant_glass"), s.box((x0 + 12, x0 + 22), 5, (z0 - r - 4, z0 - r), GOLD)
    for x in (x0 + 12, x0 + 22):
        s.box(x, (1, 4), z0 - r - 4, SILVER)


def fingers(s, xs, z):
    """装卸场：板子边上的一排金手指，每条是一个车位，停着几辆卡车。"""
    s.box((xs[0] - 2, xs[1] + 2), 0, (z - 2, z + 18), BODY)
    for n, x in enumerate(range(xs[0], xs[1] - 5, 10)):
        s.box((x, x + 6), 0, (z, z + 16), GOLD)
        if n % 3 == 1:
            s.stand("truck", x + 3, 1, z + 9)


def substation(s, x0, z0):
    """配电区：四台变压器，像一排贴片电感。"""
    s.box((x0 - 2, x0 + 24), 0, (z0 - 2, z0 + 22), "gravel")
    for k in range(4):
        x, z = x0 + 12 * (k % 2), z0 + 11 * (k // 2)
        s.box((x, x + 8), (1, 7), (z, z + 7), BODY), s.box((x, x + 1), (1, 7), (z, z + 7), SILVER), s.box((x + 7, x + 8), (1, 7), (z, z + 7), SILVER)
        for d in (2, 5):
            s.box((x + 3, x + 5), 8, z + d, COPPER), s.box(x + 4, (9, 10), z + d, WHITE)
