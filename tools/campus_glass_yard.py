"""玻璃厂区的厂外造型：沙、石灰岩和煤的料堆，烟囱和料仓，成品玻璃堆场；由 gen_campus_glass.py 调用。"""


def heaps(s, x0, z0):
    """三条长料堆：细沙、石灰岩、煤，中间一台取料机。"""
    s.box((x0 - 2, x0 + 52), 0, (z0 - 2, z0 + 52), "gravel")
    for n, key in enumerate(("sand", "limestone", "coal_block")):
        z = z0 + 8 + 17 * n
        for x in range(x0 + 3, x0 + 48):
            crest = 7 - max(0, abs(x - x0 - 25) - 16)
            for d in range(-6, 7):
                if crest - abs(d) > 0:
                    s.box(x, (1, crest - abs(d)), z + d, key)
    x = x0 + 34
    for z in (z0, z0 + 50):
        s.box((x, x + 2), (1, 12), z, "dye_yellow")
    s.box((x, x + 2), 13, (z0, z0 + 50), "dye_yellow")


def furnace_back(s):
    """大厂房北面：熔窑的两根高烟囱、一排配料筒仓和管廊。"""
    for x in (-30, -12):
        s.stack(x, -96, 3, 52, "brick", "marble")
    for n in range(4):
        s.tank(6 + 13 * n, -96, 5, 20, "panel", "dye_blue")
    s.pipe_rack((-44, -80), (96, -80), 8, ["panel", "dye_blue", "copper_block"])


def rack_yard(s, x0, z0):
    """成品堆场：一排排斜立着的大玻璃架。"""
    s.box((x0 - 2, x0 + 42), 0, (z0 - 2, z0 + 26), "concrete")
    for z in range(z0, z0 + 25, 6):
        for x in range(x0, x0 + 38, 9):
            s.box((x, x + 6), 1, (z, z + 2), "log_pine")
            s.box((x, x + 6), (2, 5), z + 1, "glass_blue")
            for d in (0, 6):
                s.box(x + d, (2, 6), z + 1, "fence_steel")
