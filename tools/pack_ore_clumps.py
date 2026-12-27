"""各种矿石的矿点：大块、明暗拉开，暗处也认得出。三档像素共用。

矿团按 16 像素单位写成椭圆（中心、半长、半短、倾角），各档按自己的像素取样，边缘逐档变细。
块面左上受光、右下背光；右下的石头压暗成描边。煤本身发黑，左上再垫一圈浅色石边。
矿团分几种形状：方块、扁团、斜条、圆粒、晶体。同形状的矿再错开或翻转排布。
黑色的矿（煤、钨）左上垫一圈浅色石边。
"""

import math

from pack_palette import rgb

UNIT = 16

# 暗面、本色、亮面、高光、描边；第六项是左上石边（只有黑色矿用）。
COLORS = {
    "coal": ("#07070c", "#14141c", "#34344a", "#c4c8e0", "#303036", "#a2a2a8"),
    "iron": ("#96583a", "#d49668", "#f2c090", "#ffe8cc", "#382e2c", None),
    "copper": ("#97401e", "#e2752c", "#ffa24c", "#ffd8a4", "#382825", None),
    "tin": ("#8298b4", "#c8dcee", "#ecf5ff", "#ffffff", "#323a44", None),
    "lead": ("#4c4a72", "#7674a6", "#a5a3d0", "#dedcfa", "#2c2a36", None),
    "gold": ("#b8860b", "#f4c430", "#ffe066", "#fff8c0", "#3a3024", None),
    "zinc": ("#548474", "#86bca8", "#bce8d4", "#f0fff8", "#2a3634", None),
    "nickel": ("#6e7c3a", "#a8b860", "#d4e290", "#f6ffd0", "#303426", None),
    "sulfur": ("#98a010", "#d4e028", "#f2fc5a", "#fdffc8", "#343422", None),
    "quartz": ("#c09c98", "#f0dcd8", "#fff4f0", "#ffffff", "#3c3434", None),
    "apatite": ("#1e6e64", "#38b09c", "#7adcc8", "#d0fff4", "#203432", None),
    "bauxite": ("#702c28", "#a84a40", "#d07462", "#f4b4a0", "#342424", None),
    "chromium": ("#1c5a38", "#2e8a52", "#5cba78", "#c0f0cc", "#202e26", None),
    "fluorite": ("#4e2c88", "#8250cc", "#b488f0", "#ecdcff", "#2a2438", None),
    "clay": ("#7a6672", "#a8929e", "#cbb8c2", "#f0e4ea", "#363034", None),
    "tungsten": ("#10182a", "#22324e", "#40588a", "#b0c4f0", "#30303a", "#a2a2a8"),
    "uranium": ("#2a7a14", "#62cc28", "#a4f452", "#eaffc0", "#22361c", None),
}
# (中心 x, 中心 y, 半长, 半短, 倾角度)
SHAPES = {
    "block": ((3.5, 3.5, 2.7, 2.1, 0), (11.5, 4.0, 2.4, 2.3, 0), (5.0, 11.0, 3.0, 2.1, 0), (12.5, 11.5, 2.2, 2.0, 0)),
    "lump": ((4.0, 4.0, 3.0, 1.8, 25), (12.0, 3.0, 2.1, 1.7, 0), (10.0, 9.0, 3.0, 1.9, -25),
             (3.5, 11.5, 2.2, 1.7, 0), (12.5, 13.5, 2.0, 1.5, 0)),
    "streak": ((4.0, 4.0, 3.4, 1.5, 45), (12.0, 4.5, 3.4, 1.5, 45), (5.5, 11.5, 3.4, 1.5, 45), (12.5, 12.0, 2.6, 1.4, 45)),
    "grain": ((3.5, 4.5, 2.1, 2.1, 0), (10.5, 3.0, 1.9, 1.9, 0), (12.5, 9.5, 2.2, 2.2, 0),
            (5.5, 11.0, 2.2, 2.2, 0), (11.0, 14.5, 1.6, 1.6, 0)),
    "crystal": ((4.0, 3.5, 3.2, 2.0, 60), (11.5, 5.0, 3.4, 2.1, -55), (4.5, 11.5, 3.4, 2.1, -30), (12.0, 12.5, 3.0, 1.9, 40)),
}
# 名字: (形状, 是否左右翻转, x 错位, y 错位)
LAYOUTS = {
    "coal": ("block", False, 0, 0), "iron": ("lump", False, 0, 0),
    "copper": ("streak", False, 0, 0), "tin": ("grain", False, 0, 0),
    "lead": ("block", True, 2, 5), "gold": ("grain", True, 3, 6),
    "zinc": ("lump", True, 0, 7), "nickel": ("streak", True, 2, 3),
    "sulfur": ("lump", False, 7, 4), "quartz": ("crystal", False, 0, 0),
    "apatite": ("crystal", True, 5, 7), "bauxite": ("grain", False, 8, 2),
    "chromium": ("block", False, 6, 9), "fluorite": ("crystal", False, 8, 8),
    "clay": ("lump", True, 9, 2), "tungsten": ("streak", False, 6, 8),
    "uranium": ("grain", True, 10, 11),
}


def _inside(name, x, y):
    """(x, y) 落在哪个矿团里：返回到团心的偏移（按半径归一），不在矿里返回 None。跨边从对面接上。"""
    shape, flip, ox, oy = LAYOUTS[name]
    x, y = (UNIT - x if flip else x) - ox, y - oy
    for i, (cx, cy, rx, ry, tilt) in enumerate(SHAPES[shape]):
        dx = (x - cx + UNIT / 2) % UNIT - UNIT / 2
        dy = (y - cy + UNIT / 2) % UNIT - UNIT / 2
        c, s = math.cos(math.radians(tilt)), math.sin(math.radians(tilt))
        u, v = (dx * c + dy * s) / rx, (dy * c - dx * s) / ry
        # 边缘按方向起伏，矿团像石块而不是圆珠；方块更方，晶体更尖。
        power = {"block": 3.0, "crystal": 1.3}.get(shape, 2.0)
        angle = math.atan2(v, u)
        bumps = 1.0 + 0.17 * math.sin(3 * angle + 2.1 * i) + 0.10 * math.sin(5 * angle + 4.3 * i)
        if (abs(u) ** power + abs(v) ** power) ** (1 / power) <= bumps:
            return (-dx if flip else dx) / rx, dy / ry
    return None


def ore(base, name):
    """在石头贴图 base 上画这种矿，返回新图。"""
    img, size = base.copy(), base.width
    shade, mid, lit, glint, edge, rim = (rgb(c) if c else None for c in COLORS[name])
    px = UNIT / size
    step = max(1, size // 32)  # 描边和受光边的宽度（像素）
    cells = [[_inside(name, (x + 0.5) * px, (y + 0.5) * px) for x in range(size)] for y in range(size)]

    def at(x, y):
        return cells[y % size][x % size]

    for y in range(size):
        for x in range(size):
            here = cells[y][x]
            if here:
                top = not at(x - step, y) or not at(x, y - step)
                bottom = not at(x + step, y) or not at(x, y + step)
                u, v = here
                if (u + 0.35) ** 2 + (v + 0.35) ** 2 < 0.06:
                    color = glint
                elif bottom and not top:
                    color = shade
                elif top and not bottom:
                    color = lit
                else:
                    color = mid
            elif at(x - step, y) or at(x, y - step) or at(x - step, y - step):
                color = edge
            elif rim and (at(x + step, y) or at(x, y + step)):
                color = rim
            else:
                continue
            img.putpixel((x, y), color)
    return img
