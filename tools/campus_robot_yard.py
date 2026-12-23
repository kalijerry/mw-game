"""机器人厂区的厂外部分：指挥亭、施工练习场、充电坪、屋顶机组和门口的机器人雕像；由 gen_campus_robot.py 调用。
指挥亭里的指挥台和工程仓是真的，往工程仓里放机器人就能派活；其余只是造型。"""
from campus_car_yard import BLUE, DARK, LAMP, PAVE, WHITE

AMBER = "dye_yellow"


def pavilion(s, x, z):
    """指挥亭：四根柱子一片白屋顶，三面玻璃；指挥台朝南，工程仓在它东边。返回指挥台的位置。"""
    s.box((x - 6, x + 6), 0, (z - 5, z + 5), WHITE), s.box((x - 7, x + 7), 6, (z - 6, z + 6), WHITE), s.box((x - 7, x + 7), 7, (z - 6, z + 6), BLUE)
    s.box((x - 5, x + 5), 6, (z - 4, z + 4), LAMP)
    for a in (-6, 6):
        s.box(x + a, (1, 5), z - 5, "plant_column"), s.box(x + a, (1, 5), z + 5, "plant_column"), s.box(x + a, (1, 5), (z - 4, z + 1), "glass")
    s.box((x - 5, x + 5), (1, 5), z - 5, "glass")
    s.put(x, 1, z - 2, "command_post"), s.put(x + 3, 1, z - 2, "work_depot")
    return x, 1, z - 2


def ground(s, xs, zs):
    """施工练习场：一圈黄边的平地，里面有砌了一半的墙、一座没盖完的桥和几堆方料，都等着机器人接手。"""
    (x0, x1), (z0, z1) = xs, zs
    s.box(xs, 0, zs, "dirt")
    for z in zs:
        s.box(xs, 0, z, AMBER)
    for x in xs:
        s.box(x, 0, zs, AMBER)
    for n, x in enumerate(range(x0 + 6, x0 + 24, 3)):
        s.box((x, x + 2), (1, 1 + n), z0 + 6, "brick")
    for x in (x0 + 30, x0 + 44):
        s.box((x, x + 2), (1, 6), (z0 + 5, z0 + 11), "concrete")
    s.box((x0 + 28, x0 + 38), 7, (z0 + 5, z0 + 11), "concrete"), s.box((x0 + 28, x0 + 38), 8, z0 + 5, "fence_steel"), s.box((x0 + 28, x0 + 38), 8, z0 + 11, "fence_steel")
    for n, key in enumerate(("cobble", "brick", "concrete", "planks", "stone")):
        x = x0 + 6 + 9 * n
        s.box((x, x + 4), (1, 2), (z1 - 9, z1 - 6), key), s.box((x + 1, x + 3), 3, (z1 - 8, z1 - 7), key)


def docks(s, x0, z, count):
    """充电坪：一排圆坪，中间一盏灯，后面立一根充电桩。"""
    for n in range(count):
        x = x0 + 11 * n
        s.disc(x, z, 4, 0, WHITE), s.disc(x, z, 3, 0, DARK), s.put(x, 0, z, LAMP)
        s.box(x, (1, 3), z - 5, WHITE), s.put(x, 4, z - 5, LAMP)


def statue(s, x, z):
    """门口的机器人雕像：白身子、黄关节、一条发亮的眼睛，右手举着一块方料。朝南。"""
    s.disc(x, z, 9, 0, PAVE), s.disc(x, z, 7, 1, WHITE), s.ring(x, z, 7, 1, LAMP)
    for a in (-3, 3):
        s.box((x + a - 1, x + a + 1), (2, 3), (z - 1, z + 3), DARK), s.box((x + a - 1, x + a + 1), (4, 6), (z - 1, z + 1), WHITE), s.box((x + a - 1, x + a + 1), 7, (z - 1, z + 1), AMBER), s.box((x + a - 1, x + a + 1), (8, 10), (z - 1, z + 1), WHITE)
    s.box((x - 4, x + 4), 11, (z - 2, z + 2), DARK), s.box((x - 5, x + 5), (12, 18), (z - 2, z + 2), WHITE), s.box((x - 3, x + 3), (14, 15), z + 3, BLUE), s.box((x - 3, x + 3), (12, 17), z - 3, DARK)
    s.box((x - 8, x - 6), (16, 18), (z - 1, z + 1), AMBER), s.box((x - 8, x - 6), (11, 15), (z - 1, z + 1), WHITE), s.box((x - 8, x - 6), 10, (z - 1, z + 1), AMBER), s.box((x - 8, x - 6), (8, 9), (z - 1, z + 1), DARK)
    s.box((x + 6, x + 8), (16, 18), (z - 1, z + 1), AMBER), s.box((x + 6, x + 8), (19, 23), (z - 1, z + 1), WHITE), s.box((x + 6, x + 8), 24, (z - 1, z + 1), AMBER), s.box((x + 5, x + 9), (25, 29), (z - 2, z + 2), "brick")
    s.box((x - 1, x + 1), 19, (z - 1, z + 1), DARK), s.box((x - 3, x + 3), (20, 24), (z - 2, z + 2), WHITE), s.box((x - 2, x + 2), 22, z + 3, "vault_panel_lit_bright"), s.box((x - 3, x + 3), 23, z + 3, WHITE), s.box((x - 3, x + 3), 21, z + 3, WHITE)
    s.box(x, (25, 27), z, "fence_steel"), s.put(x, 28, z, LAMP)


def rooftop(s, hall):
    """屋顶机组：一排白色空调箱和一根总风管，躲开天窗、排风和过滤。"""
    (x0, x1), (z0, z1), y = hall.xs, hall.zs, hall.top + 1
    busy = lambda x, z, w, d: any(s.cells.get((x + a, y - 1, z + b)) not in ("plant_roof",) for a in range(w) for b in range(d))
    for z in range(z0 + 3, z1 - 6, 7):
        for x in range(x0 + 5, x1 - 9, 12):
            if not busy(x, z, 7, 4):
                s.box((x, x + 6), (y, y + 2), (z, z + 3), WHITE), s.box((x, x + 6), y + 1, z + 3, BLUE), s.box((x + 1, x + 5), y + 3, (z + 1, z + 2), "floor_grate")
