"""32 像素的手工具和桶。金属和液体的颜色取自 16 像素原稿，木柄和铁皮固定。"""
from pack_icons32_kit import (IRON, WOOD, bevel, ellipse, fill, line, new, outline, poly, put, ramp, union)


def _haft(img, points):
    bevel(img, poly(points), WOOD, 3)
    for k in range(3):
        put(img, [(6 + k, 24 - k), (7 + k, 25 - k)], WOOD[1])
    put(img, [(9, 21), (8, 22), (13, 19), (14, 18), (15, 17)], WOOD[4])


def pickaxe(tile):
    c, img = ramp(tile, set(WOOD)), new()
    _haft(img, [(3, 27), (19, 11), (21, 13), (5, 29), (3, 29)])
    head = poly([(7, 6), (10, 3), (17, 3), (22, 5), (26, 9), (28, 14), (28, 21), (26, 21), (23, 15), (19, 11),
                 (14, 8), (7, 7)])
    bevel(img, head, c, 4, lambda x, y: -((x - 17) + (y - 10)) / 10)
    line(img, [(10, 5), (17, 5), (21, 7), (25, 11), (26, 14)], c[5])
    line(img, [(11, 4), (14, 4)], c[6])
    bevel(img, poly([(18, 9), (22, 9), (23, 13), (21, 15), (17, 11)]), c, 2)
    put(img, [(20, 11)], c[6])
    put(img, [(21, 12)], c[0])
    return outline(img, c[0], c[1])


def axe(tile):
    c, img = ramp(tile, set(WOOD)), new()
    _haft(img, [(3, 27), (22, 8), (24, 10), (5, 29), (3, 29)])
    head = poly([(11, 9), (15, 4), (21, 2), (26, 5), (29, 10), (27, 13), (22, 11), (20, 13), (19, 19), (14, 18), (11, 14)])
    bevel(img, head, c, 3, lambda x, y: -((x - 18) + (y - 10)) / 8)
    line(img, [(11, 10), (12, 13), (14, 16), (18, 17)], c[6])
    line(img, [(13, 9), (15, 6), (20, 4)], c[5])
    put(img, [(22, 8), (23, 9)], c[1])
    put(img, [(21, 8)], c[6])
    return outline(img, c[0], c[1])


def shovel(tile):
    c, img = ramp(tile, set(WOOD)), new()
    _haft(img, [(3, 27), (18, 12), (20, 14), (5, 29), (3, 29)])
    blade = poly([(15, 9), (21, 3), (26, 3), (29, 6), (29, 11), (23, 17), (19, 16), (16, 13)])
    bevel(img, blade, c, 4, lambda x, y: -((x - 22) + (y - 10)) / 8)
    line(img, [(20, 11), (25, 6)], c[2])
    line(img, [(21, 12), (26, 7)], c[6])
    bevel(img, poly([(15, 14), (17, 12), (20, 15), (18, 17)]), c, 2)
    return outline(img, c[0], c[1])


def bucket(tile):
    """空桶和装液体的桶：液面颜色是原稿里不属于铁皮的那些。"""
    liquid = {p for p in tile.getdata() if p[3] and p not in set(IRON)}
    img = new()
    body = union(poly([(6, 9), (25, 9), (22, 27), (9, 27)]), ellipse((9, 23, 22, 29)))
    bevel(img, body, IRON, 3, lambda x, y: (0, 1, 2, 1, 0, -1, -1, -2, -1)[min(8, int((x - 6) * 9 / 19))], rim=False)
    for row, inset in ((13, 0), (23, 2)):
        for x in range(7 + inset, 25 - inset):
            if body.getpixel((x, row)):
                img.putpixel((x, row), IRON[1 if x > 17 else 2])
                img.putpixel((x, row + 1), IRON[5 if x < 17 else 3])
    bevel(img, ellipse((4, 3, 27, 14)), IRON, 4, lambda x, y: -(x - 15) / 9)
    fill(img, ellipse((6, 5, 25, 12)), lambda x, y: IRON[0] if y < 9 else IRON[1])
    if liquid:
        c = ramp(tile, set(IRON))
        fill(img, ellipse((6, 7, 25, 12)), lambda x, y: c[4] if x < 19 else c[3])
        line(img, [(12, 11), (18, 11), (22, 10)], c[1])
        put(img, [(9, 9), (10, 8), (11, 8), (12, 8)], c[6])
        put(img, [(14, 10), (15, 10), (16, 10)], c[5])
    for x in (4, 5, 26, 27):
        put(img, [(x, 9), (x, 10)], IRON[2])
    return outline(img, IRON[0], IRON[1])
