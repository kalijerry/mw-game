"""32 像素的物料：宝石、团块、矿物晶簇、菌种皿、密封圈、涂层锭。颜色取自 16 像素原稿。"""
from pack_icons32_kit import bevel, ellipse, fill, line, minus, new, outline, pick, poly, put, ramp, union


def gem(tile):
    c, img = ramp(tile), new()
    for points, level in ((((16, 3), (7, 15), (16, 13)), 6), (((16, 3), (16, 13), (25, 15)), 4),
                          (((7, 15), (16, 13), (16, 29)), 3), (((16, 13), (25, 15), (16, 29)), 1)):
        bevel(img, poly(list(points)), c, level, rim=False)
    line(img, [(8, 15), (16, 13), (24, 15)], c[5])
    line(img, [(16, 4), (16, 12)], c[6])
    put(img, [(12, 9), (13, 8), (13, 9)], c[6])
    return outline(img, c[0], c[1])


def _rock(img, c, points, level):
    body = poly(points)
    cx, cy = sum(x for x, _ in points) / len(points), sum(y for _, y in points) / len(points)
    bevel(img, body, c, level, lambda x, y: -((x - cx) + (y - cy)) / 4, rim=False)
    line(img, [points[1], (round(cx), round(cy)), points[-2]], pick(c, level - 1))
    put(img, [(round(cx) - 2, round(cy) - 3), (round(cx) - 1, round(cy) - 3)], pick(c, level + 3))


def chunk(tile):
    """矿块和团料：两三块棱角石头。"""
    c, img = ramp(tile), new()
    _rock(img, c, [(12, 6), (20, 4), (26, 10), (24, 18), (16, 20), (10, 13)], 4)
    _rock(img, c, [(5, 17), (12, 14), (18, 19), (17, 27), (9, 28), (4, 23)], 3)
    _rock(img, c, [(19, 18), (26, 17), (29, 23), (24, 28), (18, 25)], 2)
    return outline(img, c[0], c[1])


def cluster(tile):
    c, img = ramp(tile), new()
    for points, level in ((((13, 5), (17, 2), (20, 8), (19, 25), (13, 25)), 4), (((5, 11), (9, 10), (15, 22), (13, 27), (8, 24)), 3),
                          (((27, 9), (23, 8), (18, 22), (19, 27), (24, 23)), 2)):
        bevel(img, poly(list(points)), c, level, rim=False)
        line(img, [points[1], points[-2]], pick(c, level + 2))
    bevel(img, ellipse((6, 23, 26, 29)), c, 1)
    return outline(img, c[0], c[1])


def dish(tile):
    """菌种皿：玻璃圆皿里几团菌落。"""
    c, img = ramp(tile), new()
    glass = ramp(tile)[2:] + [c[6], c[6]]
    colony = ramp(tile, {p for p in tile.getdata() if max(p[:3]) - min(p[:3]) <= 90})
    bevel(img, union(ellipse((3, 11, 28, 27)), ellipse((3, 8, 28, 22))), glass, 2)
    fill(img, ellipse((5, 9, 26, 20)), lambda x, y: glass[4] if x + y < 27 else glass[3])
    for x, y, r in ((9, 13, 3), (17, 11, 2), (19, 16, 3), (13, 17, 1)):
        bevel(img, ellipse((x - r, y - r, x + r, y + r)), colony, 4)
        put(img, [(x - 1, y - 1)], colony[6])
    line(img, [(6, 13), (10, 9), (15, 8)], c[6])
    return outline(img, c[0], c[1])


def ring(tile):
    c, img = ramp(tile), new()
    body = minus(ellipse((4, 4, 27, 27)), ellipse((11, 11, 20, 20)))
    bevel(img, body, c, 3, lambda x, y: -((x - 15) + (y - 15)) / 8)
    fill(img, minus(ellipse((7, 7, 24, 24)), ellipse((8, 8, 23, 23))), lambda x, y: c[5] if x + y < 31 else c[1])
    put(img, [(9, 8), (10, 7), (11, 7)], c[6])
    return outline(img, c[0], c[1])
