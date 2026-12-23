"""铜厂区的厂外造型：铜矿料场、炉渣堆场、烟囱、硫酸罐和阴极铜垛；由 gen_campus_copper.py 调用。"""


def slag_dump(s, x0, z0):
    """石墙围起的渣场，里面一道道冷下来的渣垄。"""
    s.box((x0, x0 + 50), (0, 2), (z0, z0 + 32), "cobble")
    s.box((x0 + 1, x0 + 49), (1, 2), (z0 + 1, z0 + 31), "air")
    s.box((x0 + 1, x0 + 49), 0, (z0 + 1, z0 + 31), "gravel")
    for x in range(x0 + 6, x0 + 46, 9):
        for d in range(-3, 4):
            s.box(x + d, (1, 4 - abs(d)), (z0 + 5, z0 + 27), "cooled_basalt")


def smelter_back(s):
    """大厂房北面：两根高烟囱、一排硫酸罐和管廊，东北角码着阴极铜。"""
    for x in (-32, -14):
        s.stack(x, -112, 3, 60, "concrete", "dye_red")
    for n in range(4):
        s.tank(8 + 13 * n, -112, 5, 14, "panel", "dye_yellow")
    s.pipe_rack((-46, -97), (100, -97), 8, ["dye_yellow", "panel", "copper_block"])
    for x in range(66, 110, 8):
        for z in (-92, -84):
            s.box((x, x + 4), 1, (z, z + 3), "log_pine")
            for y in (2, 4):
                s.box((x, x + 4), y, (z, z + 3), "copper_block")
