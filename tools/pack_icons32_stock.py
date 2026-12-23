"""32 像素的材料形状：锭、板、齿轮、棒、管、线轴、粉堆。颜色全部取自 16 像素原稿。"""
import math
import random

from pack_icons32_kit import (IRON, bevel, ellipse, fill, inside, line, minus, new, outline, pick, points, poly,
                              put, ramp, ramp_of, rect, union)


def ingot(tile):
    c, img = ramp(tile), new()
    top = poly([(3, 14), (19, 5), (28, 9), (12, 19)])
    bevel(img, top, c, 5, lambda x, y: -((x - 14) + (y - 12)) / 14)
    bevel(img, poly([(3, 14), (12, 19), (12, 27), (5, 23)]), c, 3)
    bevel(img, poly([(12, 19), (28, 9), (27, 17), (12, 27)]), c, 2, lambda x, y: -(x - 20) / 12)
    line(img, [(4, 14), (12, 18), (27, 9)], c[6])
    line(img, [(9, 13), (17, 8)], c[6])
    put(img, [(19, 7), (20, 7), (11, 12)], c[6])
    line(img, [(14, 14), (20, 10)], c[4])
    line(img, [(15, 15), (21, 11)], c[6])
    return outline(img, c[0], c[1])


def plate(tile):
    c, img = ramp(tile), new()
    face = poly([(4, 4), (27, 4), (27, 24), (4, 24)])
    bevel(img, face, c, 4, lambda x, y: (28 - x - y * 0.9) / 13)
    bevel(img, rect((4, 25, 27, 27)), c, 2)
    for x, y in points(face):
        if 5 < x < 26 and 5 < y < 23 and x + y in (22, 23, 24, 32):
            img.putpixel((x, y), c[6] if x + y == 23 and 8 < x < 17 else c[5])
    for x, y in ((7, 7), (23, 7), (7, 20), (23, 20)):
        put(img, [(x, y), (x + 1, y)], c[5])
        put(img, [(x, y + 1)], c[2])
        put(img, [(x + 1, y + 1)], c[1])
    return outline(img, c[0], c[1])


def gear(tile):
    c, img, mid = ramp(tile), new(), 15.5
    teeth = [(mid + r * math.cos(i * math.pi / 4 + a), mid + r * math.sin(i * math.pi / 4 + a))
             for i in range(8) for a, r in ((-.27, 10), (-.17, 13.6), (.17, 13.6), (.27, 10))]
    body = minus(poly(teeth), ellipse((11, 11, 20, 20)))
    bevel(img, body, c, 3, lambda x, y: -((x - mid) + (y - mid)) / 11)
    fill(img, minus(ellipse((8, 8, 23, 23)), ellipse((9, 9, 22, 22))), lambda x, y: c[2] if x + y < 31 else c[5])
    fill(img, minus(ellipse((10, 10, 21, 21)), ellipse((11, 11, 20, 20))), lambda x, y: c[5] if x + y < 31 else c[2])
    return outline(img, c[0], c[1])


def rod(tile):
    c, img = ramp(tile), new()
    body = union(poly([(3, 25), (23, 5), (27, 9), (7, 29)]), ellipse((2, 23, 8, 29)), ellipse((23, 4, 28, 9)))
    def round_side(x, y):
        across = (x + y - 32) / 2.6  # 负的在受光侧
        return 1.6 if -1.4 < across < -.2 else -across * 1.5
    bevel(img, body, c, 3, round_side, rim=False)
    cap = ellipse((22, 4, 28, 10))
    bevel(img, cap, c, 4)
    put(img, [(25, 6), (24, 7)], c[6])
    return outline(img, c[0], c[1])


def tube(tile):
    c, img = ramp(tile), new()
    body = union(poly([(3, 22), (19, 6), (27, 14), (11, 30)]), ellipse((2, 20, 13, 31)))
    def round_side(x, y):
        across = (x + y - 33) / 4.5
        return 1.8 if -1.2 < across < -.5 else -across * 1.6
    bevel(img, body, c, 3, round_side, rim=False)
    mouth = ellipse((18, 4, 29, 15))
    bevel(img, mouth, c, 4)
    fill(img, ellipse((20, 6, 27, 13)), lambda x, y: c[0] if x + y < 33 else c[2])
    line(img, [(7, 24), (16, 15)], c[6])
    return outline(img, c[0], c[1])


def wire(tile):
    iron = set(IRON) | set(ramp_of("1e2430 5a677d 8896ad b8c6d8"))
    c, img = ramp(tile, iron), new()
    shade = [0, 1, 2, 2, 1, 1, 0, 0, -1, -1, -1, -2, -2, -2, -3]

    def winding(x, y):
        turn = (y + (x - 7) // 5) % 3
        return c[max(1, min(6, shade[x - 7] + 3 + (1 if turn == 0 else -1 if turn == 2 else 0)))]
    fill(img, rect((7, 8, 21, 23)), winding)
    for top, bottom in ((3, 7), (24, 28)):
        flange = union(rect((5, top + 1, 23, bottom - 1)), rect((6, top, 22, bottom)))
        bevel(img, flange, IRON, 3, lambda x, y: -(x - 12) / 8)
        line(img, [(8, top + 1), (14, top + 1)], IRON[5])
    bevel(img, ellipse((10, 3, 18, 5)), IRON, 1)
    line(img, [(21, 19), (24, 19), (25, 21), (25, 23), (27, 25), (29, 25)], c[3], 2)
    line(img, [(22, 19), (24, 19), (26, 22), (27, 24), (29, 24)], c[5])
    return outline(img, IRON[0], c[0])


def _grains(img, heap, c, count, seed):
    rnd = random.Random(seed)
    for _ in range(count):
        x, y = rnd.randrange(3, 28), rnd.randrange(9, 28)
        if all(inside(heap, x + a, y + b) for a in (-1, 1, 2) for b in (-1, 1, 2)):
            level = c.index(img.getpixel((x, y))) if img.getpixel((x, y)) in c else 3
            put(img, [(x, y), (x + 1, y)], pick(c, level + 2))
            put(img, [(x, y + 1), (x + 1, y + 1)], c[max(1, level - 1)])


def _crumbs(img, c, spots):
    for x, y in spots:
        put(img, [(x, y)], c[3])
        put(img, [(x, y - 1)], c[5])


def powder(tile):
    c, img = ramp(tile), new()
    heap = union(poly([(2, 26), (9, 16), (14, 8), (17, 7), (21, 12), (25, 18), (29, 26)]), ellipse((3, 21, 28, 29)))
    bevel(img, heap, c, 3, lambda x, y: -((x - 13) + (y - 17) * 0.8) / 7, rim=False)
    _grains(img, heap, c, 46, 7)
    img = outline(img, c[0], c[1])
    _crumbs(img, c, ((1, 29), (29, 29), (6, 30), (30, 22)))
    return img


def fines(tile):
    """细粉比粗粉低而宽。"""
    c, img = ramp(tile), new()
    heap = union(ellipse((4, 21, 27, 29)), poly([(5, 24), (11, 18), (15, 16), (19, 17), (26, 24)]))
    bevel(img, heap, c, 3, lambda x, y: -((x - 14) + (y - 22) * 1.4) / 7, rim=False)
    _grains(img, heap, c, 30, 11)
    img = outline(img, c[0], c[1])
    _crumbs(img, c, ((1, 28), (29, 24), (30, 29), (7, 18)))
    return img
