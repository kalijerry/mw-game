"""面板厂区的厂外部分：楼面上的横幅大屏、弧形巨幕广场、屋顶风机、气体站、冷却塔和立体仓库；由 gen_campus_display.py 调用。都只是造型。"""
import math

from campus_car_yard import DARK, LAMP, PAVE, WHITE

SKY = ("dye_violet", "dye_magenta", "dye_rose", "dye_red", "dye_orange", "dye_yellow")
RAIL, WALK = "catwalk_rail_steel", "catwalk_steel"


def picture(u, v):
    """屏上的画：`u` 从左到右、`v` 从下到上，都是 0 到 1。落日、两层远山和映着光的湖面。"""
    if v < .26:
        glint = abs(u - .62) < .05 + .12 * (.26 - v) and int(v * 100) % 3
        return "dye_yellow" if glint else "dye_azure" if int(v * 60 + u * 9) % 4 == 0 else "dye_blue"
    dip = .16 * math.exp(-((u - .62) * 7) ** 2)
    near = .34 - dip / 2 + .13 * abs(math.sin(u * 7.1 + .4)) + .05 * math.sin(u * 23)
    far = .44 - dip + .2 * abs(math.sin(u * 4.3 + 1.9)) + .03 * math.sin(u * 31)
    if v < near:
        return "dye_teal"
    if v < far:
        return WHITE if v > far - .05 and far > .57 else "dye_azure"
    if math.hypot((u - .62) * 1.9, v - .62) < .14:
        return "dye_yellow"
    return SKY[max(0, min(5, int((1 - v) * 9.5)))]


def ribbon(s, xs, z, y0, y1):
    """贴在南墙外的横幅大屏：流动的彩色波浪，四边深色框。"""
    s.box((xs[0] - 1, xs[1] + 1), (y0 - 1, y1 + 1), z, DARK)
    for x in range(xs[0], xs[1] + 1):
        for y in range(y0, y1 + 1):
            wave = (x - xs[0]) / 9 + 1.3 * math.sin((x - xs[0]) / 13 + (y - y0) * .28)
            s.put(x, y, z + 1, (*SKY, "dye_lime", "dye_green", "dye_teal", "dye_cyan", "dye_azure", "dye_blue")[int(wave) % 12])
    s.box((xs[0] - 1, xs[1] + 1), y0 - 2, z, LAMP)


def giant(s, cx, cz, r=40, h=30):
    """弧形巨幕：半圈弧墙朝南，背后是斜撑，前面是台阶看台和水池。"""
    s.disc(cx, cz + 6, r - 3, 0, PAVE)
    lo, hi = 205, 335
    for x in range(cx - r - 3, cx + r + 4):
        for z in range(cz - r - 3, cz + 1):
            d, a = math.hypot(x - cx, z - cz), math.degrees(math.atan2(z - cz, x - cx)) % 360
            if not (lo - 1 <= a <= hi + 1 and r - 1.5 <= d < r + 1.5):
                continue
            edge = a < lo or a > hi
            for y in range(1, h + 1):
                back = d >= r - .4
                frame = edge or y < 5 or y == h
                s.put(x, y, z, DARK if back or frame else picture((a - lo) / (hi - lo), (y - 5) / (h - 6)))
            if y == h and not edge:
                s.put(x, h + 1, z, LAMP if int(a) % 6 == 0 else WHITE)
    for a in range(lo + 5, hi, 12):
        c, k = math.cos(math.radians(a)), math.sin(math.radians(a))
        for y in range(1, h - 3):
            far = (h - 3 - y) * .3
            for q in range(int(far) + 2):
                s.put(cx + c * (r + 1.6 + q), y, cz + k * (r + 1.6 + q), WHITE if q > far - .2 else "plant_truss")
    # 看台：三级弧形台阶，中间留走道。
    for n in range(3):
        for x in range(cx - 26, cx + 27):
            for z in range(cz + 4, cz + 34):
                if 14 + 5 * n <= math.hypot(x - cx, z - cz) < 17 + 5 * n and abs(x - cx) > 2:
                    s.box(x, (1, 1 + n), z, WHITE)
    s.disc(cx, cz - 14, 9, 0, "water"), s.ring(cx, cz - 14, 10, 1, WHITE)


def fans(s, hall):
    """屋顶密布的风机：成排的方箱，两条检修走道，北边一排新风机组和总风管。"""
    (x0, x1), (z0, z1), y = hall.xs, hall.zs, hall.top + 1
    for z in range(z0 + 16, z1 - 4, 4):
        for x in range(x0 + 5, x1 - 4, 5):
            if any(s.cells.get((x + a, y - 1, z + b)) in ("plant_exhaust", "plant_filter_t1", "glass") for a in range(3) for b in range(3)):
                continue
            s.box((x, x + 2), y, (z, z + 2), "panel"), s.box((x, x + 2), y + 1, (z, z + 2), WHITE), s.put(x + 1, y + 1, z + 1, "floor_grate")
    for x in range(x0 + 6, x1 - 14, 18):
        s.box((x, x + 12), (y, y + 4), (z0 + 3, z0 + 9), WHITE), s.box((x, x + 12), y + 2, z0 + 9, "dye_blue"), s.box((x + 1, x + 11), y + 5, (z0 + 4, z0 + 8), "floor_grate")
        s.box((x + 5, x + 7), (y, y + 2), (z0 + 10, z0 + 13), "metal_block")
    s.box((x0 + 4, x1 - 4), (y, y + 2), (z0 + 12, z0 + 14), "metal_block")


def gas_yard(s, x0, z0):
    """气体站：三只球罐、一排立式液罐和三座吸收塔，一条管廊通进厂房北墙。"""
    s.box((x0, x0 + 96), 0, (z0, z0 + 24), PAVE)
    for n in range(3):
        cx = x0 + 9 + 17 * n
        for a in range(0, 360, 60):
            s.box(round(cx + 5 * math.cos(math.radians(a))), (1, 7), round(z0 + 11 + 5 * math.sin(math.radians(a))), "plant_column")
        s.sphere(cx, 10, z0 + 11, 6, WHITE, "dye_blue")
    for n in range(4):
        s.tank(x0 + 56 + 9 * n, z0 + 8, 3, 14, WHITE, ("dye_teal", "dye_blue")[n % 2])
    for n in range(3):
        cx = x0 + 60 + 13 * n
        s.disc(cx, z0 + 19, 2, (1, 24), "metal_block"), s.ring(cx, z0 + 19, 3, 12, WALK), s.ring(cx, z0 + 19, 3, 20, WALK), s.disc(cx, z0 + 19, 1, (25, 31), WHITE)
    s.pipe_rack((x0, z0 + 25), (x0 + 96, z0 + 25), 8, ("dye_blue", "dye_teal", "metal_block", "dye_yellow", "metal_block", None))


def coolers(s, x0, z0, count=5):
    """冷却塔排：方塔，底下进风百叶，顶上一圈风筒。"""
    for n in range(count):
        x = x0 + 11 * n
        s.box((x, x + 9), 0, (z0, z0 + 9), PAVE), s.box((x, x + 9), (1, 9), (z0, z0 + 9), WHITE), s.box((x, x + 9), (2, 4), (z0, z0 + 9), "floor_grate")
        s.ring(x + 4, z0 + 4, 4, (10, 12), DARK), s.disc(x + 4, z0 + 4, 3, 10, "floor_grate")


def warehouse(s, xs, zs, h=30):
    """成品立体库：高出厂房一头的白方盒，竖着一道道色条，南面一排装车位。"""
    s.box(xs, (0, h), zs, WHITE), s.box(xs, h, zs, "plant_roof")
    for x in range(xs[0] + 4, xs[1] - 2, 8):
        for z in (zs[0], zs[1]):
            s.box((x, x + 1), (8, h - 3), z, ("dye_blue", "dye_teal", "dye_azure")[x // 8 % 3])
    for z in range(zs[0] + 4, zs[1] - 2, 8):
        for x in xs:
            s.box(x, (8, h - 3), (z, z + 1), ("dye_blue", "dye_teal", "dye_azure")[z // 8 % 3])
    for n, x in enumerate(range(xs[0] + 3, xs[1] - 5, 9)):
        s.box((x, x + 4), (1, 5), zs[1], DARK), s.box((x - 1, x + 5), 6, (zs[1] + 1, zs[1] + 3), "dye_blue")
        if n % 2 == 0:
            s.stand("truck", x + 2, 1, zs[1] + 9)


