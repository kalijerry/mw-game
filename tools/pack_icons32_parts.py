"""32 像素的模块化工具部件，以及刻着同样轮廓的模具和图样。颜色取自 16 像素原稿。"""
from PIL import Image

from pack_icons32_kit import (bevel, ellipse, fill, line, minus, new, outline, poly, put, ramp,
                              ramp_of, rect, union)


def _bar(a, b, width):
    (x0, y0), (x1, y1), h = a, b, width / 2
    return poly([(x0 - h, y0 - h), (x1 - h, y1 - h), (x1 + h, y1 + h), (x0 + h, y0 + h)])


# 每个部件的轮廓；刃口朝右上。
SHAPES = {
    "knife": lambda: union(poly([(9, 21), (19, 9), (27, 4), (26, 11), (13, 25)]), _bar((6, 25), (10, 22), 5)),
    "sword": lambda: union(poly([(8, 20), (23, 5), (29, 2), (27, 9), (12, 24)]), _bar((6, 26), (9, 23), 3),
                           poly([(5, 18), (8, 16), (16, 24), (14, 27)])),
    "spear": lambda: union(poly([(15, 11), (28, 3), (21, 17), (15, 17)]), _bar((5, 27), (15, 17), 4)),
    "cleaver": lambda: union(poly([(9, 13), (21, 2), (29, 10), (17, 22)]), _bar((6, 25), (13, 19), 5)),
    "axe": lambda: union(poly([(10, 9), (15, 4), (22, 3), (27, 7), (29, 14), (26, 19), (22, 14), (18, 14), (15, 19),
                               (11, 14)]), _bar((12, 21), (18, 14), 4)),
    "pickaxe": lambda: union(poly([(6, 7), (10, 3), (19, 4), (25, 8), (28, 13), (29, 24), (26, 24), (23, 15),
                                   (18, 11), (12, 9), (6, 9)]), _bar((14, 18), (20, 12), 5)),
    "mattock": lambda: union(poly([(7, 8), (11, 3), (16, 8), (22, 9), (29, 12), (29, 17), (24, 19), (20, 15),
                                   (13, 13)]), _bar((11, 21), (19, 12), 5)),
    "hammer": lambda: union(poly([(10, 8), (17, 2), (30, 15), (23, 22)]), _bar((6, 26), (16, 16), 4)),
    "shovel": lambda: union(poly([(15, 10), (22, 3), (28, 4), (29, 10), (22, 17), (18, 16)]),
                            _bar((6, 26), (17, 15), 4)),
    "binding": lambda: union(_bar((8, 8), (23, 23), 7), poly([(23, 4), (27, 8), (8, 27), (4, 23)]),
                             ellipse((11, 11, 20, 20))),
    "handle": lambda: union(_bar((8, 24), (23, 9), 6), ellipse((3, 21, 11, 29)), ellipse((20, 4, 28, 12))),
}


def part(kind, tile):
    c, img = ramp(tile), new()
    shape = SHAPES[kind]()
    bevel(img, shape, c, 3, lambda x, y: -((x - 16) + (y - 16)) / 9 + (1 if x + y < 30 else 0))
    if kind == "binding":
        bevel(img, ellipse((12, 12, 19, 19)), c, 4)
        put(img, [(15, 15), (16, 16)], c[0])
    elif kind == "handle":
        for k in (-4, 0, 4):  # 缠绕的横纹
            for i in range(-3, 4):
                x, y = 16 + k + i, 15 - k + i
                if shape.getpixel((x, y)):
                    img.putpixel((x, y), c[1])
                    if shape.getpixel((x - 1, y)):
                        img.putpixel((x - 1, y), c[5])
    elif kind in ("knife", "sword", "spear"):
        line(img, [(12, 20), (24, 8)], c[6])
        line(img, [(13, 21), (23, 11)], c[2])
    else:
        put(img, [(16, 16), (17, 17)], c[1])
        put(img, [(16, 15), (17, 16)], c[6])
    return outline(img, c[0], c[1])


GOLD = ramp_of("3b240a 6b4512 a06c20 c8902c e0b04a f2d27a fff0b8")
BLUE = ramp_of("0c1c38 14305a 1f4a80 2c629e 3d7cb8 6aa0d4 a8cdee")


def _card(kind, c, ink, shadow):
    """模具（金）和图样（蓝）：一块板，中间是部件的轮廓。"""
    img = new()
    bevel(img, rect((2, 2, 29, 29)), c, 3, lambda x, y: -((x - 16) + (y - 16)) / 14)
    fill(img, minus(rect((4, 4, 27, 27)), rect((5, 5, 26, 26))), lambda x, y: c[1] if x + y < 31 else c[5])
    sign = SHAPES[kind]().resize((22, 22), Image.NEAREST)
    mask = Image.new("L", (32, 32), 0)
    mask.paste(sign, (5, 5))
    for x, y in [(x, y) for y in range(32) for x in range(32) if mask.getpixel((x, y))]:
        img.putpixel((x + 1, y + 1), shadow)
    fill(img, mask, lambda x, y: ink)
    return outline(img, c[0], c[1])


def mold(kind, tile):
    return _card(kind, GOLD, GOLD[0], GOLD[6])


def pattern(kind, tile):
    return _card(kind, BLUE, BLUE[6], BLUE[0])
