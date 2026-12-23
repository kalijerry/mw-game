"""32 像素的库网石材和晶体：台阶、楼梯、晶体、晶种、圆珠。颜色取自 16 像素原稿。"""
from pack_icons32_kit import (bevel, ellipse, fill, inside, line, new, outline, pick, points, poly, put, ramp,
                              union)

def _box(img, c, x, y, w, depth, height):
    """等轴小方块：(x, y) 是顶面左角，w 是半宽，depth 是顶面半高。"""
    top = poly([(x, y), (x + w, y - depth), (x + 2 * w, y), (x + w, y + depth)])
    left = poly([(x, y), (x + w, y + depth), (x + w, y + depth + height), (x, y + height)])
    right = poly([(x + w, y + depth), (x + 2 * w, y), (x + 2 * w, y + height), (x + w, y + depth + height)])
    bevel(img, top, c, 5, rim=False)
    bevel(img, left, c, 3, rim=False)
    bevel(img, right, c, 1, rim=False)
    line(img, [(x + 1, y), (x + w, y + depth - 1), (x + 2 * w - 1, y)], c[6])
    line(img, [(x + w, y + depth), (x + w, y + depth + height - 1)], c[4])


def slab(tile):
    c, img = ramp(tile), new()
    _box(img, c, 2, 16, 14, 7, 6)
    return outline(img, c[0], c[1])


def stairs(tile):
    c, img = ramp(tile), new()
    _box(img, c, 9, 8, 10, 5, 7)    # 后面高的一级
    _box(img, c, 2, 18, 10, 5, 6)   # 前面低的一级
    return outline(img, c[0], c[1])


def crystal(tile):
    c, img = ramp(tile), new()
    faces = ((((16, 2), (9, 9), (12, 16), (16, 12)), 6), (((16, 2), (23, 9), (20, 16), (16, 12)), 4),
             (((9, 9), (9, 23), (12, 25), (12, 16)), 4), (((12, 16), (16, 12), (16, 30), (12, 25)), 5),
             (((16, 12), (20, 16), (20, 25), (16, 30)), 2), (((23, 9), (23, 23), (20, 25), (20, 16)), 1))
    for points, level in faces:
        bevel(img, poly(list(points)), c, level, rim=False)
    line(img, [(16, 3), (16, 11)], c[6])
    put(img, [(12, 8), (13, 7), (13, 8), (14, 18)], c[6])
    return outline(img, c[0], c[1])


def seed(tile):
    c, img = ramp(tile), new()
    for points, level in ((((9, 14), (15, 9), (18, 15), (13, 21), (8, 19)), 4),
                          (((17, 17), (23, 14), (26, 20), (22, 26), (16, 23)), 3),
                          (((8, 23), (12, 21), (15, 26), (11, 29), (7, 27)), 2)):
        body = poly(list(points))
        bevel(img, body, c, level, lambda x, y: -((x - points[0][0]) + (y - points[0][1])) / 9)
        put(img, [(points[1][0] - 1, points[1][1] + 2)], c[6])
    return outline(img, c[0], c[1])


def orb(tile):
    c, img = ramp(tile), new()
    ball = ellipse((5, 5, 26, 26))
    fill(img, ball, lambda x, y: pick(c, 5.6 - ((x - 11) ** 2 + (y - 11) ** 2) ** .5 / 3.2))
    fill(img, ellipse((9, 8, 13, 11)), lambda x, y: c[6])
    put(img, [(21, 23), (22, 22), (23, 21), (23, 20)], c[3])
    return outline(img, c[0], c[1])


def dust(tile):
    c, img = ramp(tile), new()
    heap = union(ellipse((3, 19, 28, 28)), poly([(5, 22), (12, 13), (16, 11), (19, 13), (27, 23)]))
    bevel(img, heap, c, 3, lambda x, y: -((x - 13) + (y - 19) * 1.3) / 6, rim=False)
    for x, y in ((11, 17), (15, 14), (18, 19), (9, 23), (21, 23), (14, 22), (24, 25), (16, 25)):
        put(img, [(x, y), (x + 1, y)], c[6])
        put(img, [(x + 1, y + 1)], c[1])
    return outline(img, c[0], c[1])


def cube(tile):
    """方块类物品：三个面按原稿明暗重画，纹样从原稿放大后贴回，棱线提亮。"""
    big = tile.resize((32, 32), 0)
    c, img = ramp(tile), new()
    img.alpha_composite(big)
    alpha = big.getchannel("A")
    fill(img, alpha, lambda x, y: big.getpixel((x, y)))
    for x, y in points(alpha):
        here = big.getpixel((x, y))
        level = min(range(7), key=lambda i: sum((a - b) ** 2 for a, b in zip(c[i], here[:3])))
        if (x * 7 + y * 13) % 11 == 0 and 0 < level < 6:  # 面上的颗粒
            img.putpixel((x, y), c[level - 1])
            if inside(alpha, x - 1, y):
                img.putpixel((x - 1, y), c[min(6, level + 1)])
    left, top, right, bottom = alpha.getbbox()
    mid, ridge = (left + right) // 2, top + (bottom - top) // 4
    line(img, [(left + 1, ridge), (mid, 2 * ridge - top - 1), (right - 2, ridge)], c[6])
    line(img, [(mid, 2 * ridge - top), (mid, bottom - 2)], c[4])
    line(img, [(left + 2, ridge - 1), (mid - 1, top + 1)], c[5])
    return outline(img, c[0], c[1])
