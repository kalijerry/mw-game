"""32 像素的库网手持工具和单件。金属用固定的钢色，发光部分取自 16 像素原稿。"""
from pack_icons32_kit import (IRON, bevel, ellipse, fill, line, luma, minus, new, outline, poly, put, ramp,
                              rect, union)

GRIP = IRON[:2] + IRON[1:6]


def _glow(tile):
    """原稿里鲜艳的颜色排成 7 级。"""
    plain = {p for p in tile.getdata() if max(p[:3]) - min(p[:3]) <= 60}
    return ramp(tile, plain)


def _done(img):
    return outline(img, IRON[0], IRON[1])


def _handle(img, top, bottom=(5, 27)):
    (x0, y0), (x1, y1) = bottom, top
    body = poly([(x0 - 2, y0), (x1 - 2, y1), (x1 + 1, y1 + 3), (x0 + 1, y0 + 3)])
    bevel(img, body, GRIP, 3)
    for k in (2, 5, 8):
        line(img, [(x0 - 1 + k, y0 - k), (x0 + 1 + k, y0 - k + 2)], IRON[0])


def wrench(tile):
    c, img = _glow(tile), new()
    _handle(img, (19, 11))
    head = minus(ellipse((15, 2, 29, 16)), poly([(22, 9), (24, 0), (32, 8)]))
    bevel(img, head, c, 3, lambda x, y: -((x - 21) + (y - 8)) / 7)
    put(img, [(19, 8), (19, 7)], c[6])
    return _done(img)


def staff(tile):
    c, img = _glow(tile), new()
    _handle(img, (21, 9), (4, 26))
    fill(img, ellipse((19, 3, 28, 12)), lambda x, y: c[6] if x + y < 30 else c[4] if x + y < 33 else c[2])
    bevel(img, poly([(18, 10), (20, 8), (24, 12), (22, 14)]), IRON, 4)
    put(img, [(29, 3), (17, 4), (28, 14)], c[5])
    return _done(img)


def cutter(tile):
    c, img = _glow(tile), new()
    _handle(img, (13, 17))
    blade = poly([(12, 16), (24, 4), (29, 2), (27, 7), (15, 19)])
    bevel(img, blade, c, 4)
    line(img, [(14, 16), (26, 4)], c[6])
    bevel(img, poly([(9, 15), (12, 13), (18, 19), (15, 22)]), IRON, 3)
    return _done(img)


def cannon(tile):
    c, img = _glow(tile), new()
    bevel(img, poly([(8, 19), (13, 17), (15, 29), (10, 30)]), GRIP, 2)
    bevel(img, poly([(3, 12), (20, 8), (22, 17), (5, 21)]), IRON, 3)
    bevel(img, poly([(19, 7), (28, 5), (30, 15), (21, 18)]), IRON, 4)
    fill(img, ellipse((26, 6, 30, 14)), lambda x, y: c[4] if y < 10 else c[2])
    fill(img, rect((9, 12, 13, 15)), lambda x, y: c[6] if y < 14 else c[3])
    line(img, [(16, 10), (17, 18)], IRON[1])
    return _done(img)


def painter(tile):
    c, img = _glow(tile), new()
    bevel(img, rect((5, 4, 24, 13)), c, 4, lambda x, y: -(y - 8) / 3)
    for x in (4, 25):
        bevel(img, rect((x - 1, 6, x + 1, 11)), IRON, 3)
    line(img, [(27, 9), (29, 9), (29, 17), (16, 18), (16, 22)], IRON[4], 2)
    bevel(img, rect((13, 21, 19, 29)), GRIP, 3)
    put(img, [(10, 15), (10, 16), (20, 15)], c[4])
    return _done(img)


def compass(tile):
    c, img = _glow(tile), new()
    bevel(img, ellipse((3, 3, 28, 28)), IRON, 3, lambda x, y: -((x - 15) + (y - 15)) / 9)
    fill(img, ellipse((7, 7, 24, 24)), lambda x, y: IRON[1] if x + y < 30 else IRON[2])
    bevel(img, poly([(21, 9), (17, 17), (14, 14)]), c, 5, rim=False)
    bevel(img, poly([(10, 22), (14, 14), (17, 17)]), IRON, 5, rim=False)
    put(img, [(15, 15), (16, 16)], IRON[6])
    for spot in ((15, 8), (16, 8), (15, 23), (16, 23), (8, 15), (8, 16), (23, 15), (23, 16)):
        put(img, [spot], IRON[5])
    return _done(img)


def probe(tile):
    c, img = _glow(tile), new()
    bevel(img, rect((6, 8, 24, 27)), IRON, 3, lambda x, y: -((x - 15) + (y - 17)) / 12)
    bevel(img, rect((9, 11, 21, 19)), c, 1, rim=False)
    line(img, [(10, 16), (12, 16), (14, 13), (16, 17), (18, 15), (20, 15)], c[6])
    line(img, [(21, 8), (21, 2)], IRON[4], 2)
    fill(img, ellipse((19, 1, 23, 4)), lambda x, y: c[5])
    for x in (10, 14, 18):
        bevel(img, rect((x, 22, x + 2, 24)), c if x == 14 else IRON, 4)
    return _done(img)


def pocket(tile):
    c, img = _glow(tile), new()
    bevel(img, union(rect((8, 3, 23, 28)), rect((9, 2, 22, 29))), IRON, 3, lambda x, y: -(x - 15) / 8)
    bevel(img, rect((11, 6, 20, 18)), c, 2, rim=False)
    for y in (9, 12, 15):
        line(img, [(13, y), (18, y)], c[5])
    bevel(img, ellipse((13, 21, 18, 26)), IRON, 4)
    return _done(img)


def entropy(tile):
    c, img = _glow(tile), new()
    cold = sorted(c, key=luma)
    _handle(img, (16, 14))
    fill(img, ellipse((14, 3, 28, 17)), lambda x, y: cold[5] if x + y < 30 else cold[2])
    line(img, [(15, 17), (27, 4)], IRON[5], 2)
    put(img, [(18, 6), (19, 6), (18, 7)], cold[6])
    return _done(img)


def crank(tile):
    c, img = ramp(tile), new()
    line(img, [(8, 23), (8, 13), (22, 13), (22, 7)], c[3], 3)
    bevel(img, ellipse((17, 2, 27, 11)), c, 4)
    bevel(img, rect((4, 22, 12, 28)), IRON, 3)
    put(img, [(20, 4), (21, 4), (9, 14)], c[6])
    return outline(img, c[0], c[1])


def cable(tile):
    """干线和灯线：两端接头中间一段线。"""
    c, img = _glow(tile), new()
    bevel(img, poly([(6, 22), (22, 6), (26, 10), (10, 26)]), c, 3, lambda x, y: -(x + y - 32) / 2.5)
    for x, y in ((3, 22), (19, 6)):
        bevel(img, poly([(x, y), (x + 3, y - 3), (x + 10, y + 4), (x + 7, y + 7)]), IRON, 3)
    line(img, [(11, 19), (19, 11)], c[6])
    return _done(img)


def pylon(tile):
    c, img = _glow(tile), new()
    bevel(img, rect((6, 24, 25, 29)), IRON, 3)
    bevel(img, poly([(11, 24), (13, 12), (18, 12), (20, 24)]), IRON, 4)
    bevel(img, poly([(16, 2), (21, 8), (16, 14), (11, 8)]), c, 4, rim=False)
    put(img, [(14, 6), (15, 5), (14, 7)], c[6])
    for x in (6, 25):
        line(img, [(x, 23), (x, 15)], IRON[3], 2)
        put(img, [(x, 13), (x, 14)], c[5])
    return _done(img)
