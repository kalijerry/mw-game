"""水泥厂区的厂外部分：石灰石堆场、预热塔、斜置长窑、成排料仓、烟囱、皮带廊和办公楼；只是造型。由 gen_campus_cement.py 调用。"""
import math

from campus_car_yard import BLUE, DARK, LAMP, PAVE, WHITE

IRON, STEEL, WALK, RAIL = "iron_block", "metal_block", "catwalk_steel", "catwalk_rail_steel"


def heap(s, cx, cz, r, key):
    """锥形料堆。"""
    for y in range(r):
        s.disc(cx, cz, r - y, y + 1, key)


def tower(s, x0, z0, floors=8, step=8):
    """预热塔：钢框架里五级旋风筒一路往下错开排，顶上是风机和吊机。"""
    x1, z1, top = x0 + 16, z0 + 16, floors * step
    for x in (x0, x0 + 8, x1):
        for z in (z0, z1):
            s.box(x, (1, top), z, "plant_column")
    for n in range(1, floors + 1):
        y = n * step
        s.box((x0, x1), y, (z0, z1), WALK)
        s.box((x0 + 4, x1 - 4), y, (z0 + 4, z1 - 4), "air")
        for z in (z0, z1):
            s.box((x0, x1), y + 1, z, RAIL)
        for x in (x0, x1):
            s.box(x, y + 1, (z0, z1), RAIL)
        s.beam((x0, y - step + 1, z1), (x0 + 8, y - 1, z1), "plant_truss")
        s.beam((x1, y - step + 1, z0), (x0 + 8, y - 1, z0), "plant_truss")
    for n in range(5):
        cx, y = x0 + (5 if n % 2 else 11), 14 + n * 9
        for d in range(4):
            s.disc(cx, z0 + 8, 1 + d, y + d, STEEL)
        for d in range(4, 8):
            s.disc(cx, z0 + 8, 4, y + d, WHITE if d != 6 else "dye_yellow")
    s.box(x0 + 8, (1, top), z0 + 8, "dye_yellow")
    s.box((x0 + 4, x0 + 12), (top + 1, top + 5), (z0 + 4, z0 + 12), DARK)
    s.box((x0 + 7, x0 + 9), (top + 6, top + 12), (z0 + 7, z0 + 9), IRON)
    s.beam((x0 + 8, top + 12, z0 + 8), (x1 + 8, top + 12, z0 + 8), IRON)


def long_kiln(s, a, b, r=4):
    """斜置长窑：从预热塔脚下一路往下斜到篦冷机房，几道轮带坐在墩子上。"""
    (x0, y0, z), (x1, y1, _) = a, b
    for x in range(x0, x1 + 1):
        t = (x - x0) / (x1 - x0)
        cy = round(y0 + (y1 - y0) * t)
        band = (x - x0) % 24 in (10, 11)
        rr = r + 1 if band else r
        key = IRON if band else "dye_red" if 0.62 < t < 0.8 else STEEL
        for dy in range(-rr, rr + 1):
            for dz in range(-rr, rr + 1):
                if rr - 1.3 < math.hypot(dy, dz) <= rr + 0.4:
                    s.put(x, cy + dy, z + dz, key)
        if band:
            s.box(x, (1, cy - rr - 1), (z - 3, z + 3), "concrete")
    gear = x0 + (x1 - x0) // 2
    gy = round((y0 + y1) / 2)
    for dy in range(-r - 2, r + 3):
        for dz in range(-r - 2, r + 3):
            if r + 0.4 < math.hypot(dy, dz) <= r + 2.2:
                s.put(gear, gy + dy, z + dz, "dye_yellow")
    s.box((gear - 2, gear + 2), (1, gy - r - 3), (z + 5, z + 9), BLUE)


def silo(s, cx, cz, r, h):
    s.tank(cx, cz, r, h, "concrete", DARK, STEEL)
    s.box((cx - 2, cx + 2), (h + 3, h + 5), (cz - 2, cz + 2), WHITE)


def cooler_house(s, x0, z0):
    s.hall((x0, x0 + 22), (z0, z0 + 16), 12, accent="dye_red", bay=7, bands=((8, 9),))
    s.vents((x0 + 2, x0 + 22), (z0 + 2, z0 + 16), 14)


def office(s, x, z):
    s.hall((x, x + 26), (z, z + 12), 9, wall=WHITE, accent=BLUE, bay=6, bands=((2, 3), (6, 7)))
    s.door(x + 12, z + 12, 3, 3)
    s.box((x + 6, x + 20), 12, z + 6, LAMP)


def yard(s):
    # 石灰石、黏土和煤的露天堆场，一条皮带廊送进厂房北墙外的原料仓。
    heap(s, -96, -66, 11, "limestone"), heap(s, -96, -38, 8, "clay"), heap(s, -96, -14, 7, "ore_coal")
    for z in (-68, -52, -36):
        silo(s, -66, z, 6, 22)
    s.gallery((-96, 14, -66), (-66, 26, -68), "plant_wall", "plant_window_band")
    # 预热塔在北面，长窑往东斜下去进篦冷机房。
    tower(s, -44, -116)
    long_kiln(s, (-28, 20, -108), (66, 9, -108))
    cooler_house(s, 66, -116)
    s.gallery((-60, 24, -68), (-44, 52, -108), "plant_wall", "plant_window_band", leg=10)
    silo(s, 108, -108, 11, 24)
    s.dome(108, -108, 11, 26, STEEL)
    s.gallery((88, 14, -108), (108, 32, -108), "plant_wall", "plant_window_band", leg=8)
    # 成排水泥仓和装车道。
    for x in (48, 66, 84, 102):
        silo(s, x, -52, 7, 36)
    s.gallery((42, 40, -52), (102, 40, -52), "plant_wall", "plant_window_band", leg=0)
    s.gallery((106, 32, -97), (102, 40, -52), "plant_wall", "plant_window_band", leg=0)
    s.stack(-60, -108, 4, 70, "concrete", "dye_red")
    office(s, 44, -18)
    s.box((38, 116), 0, (-44, -34), PAVE)
