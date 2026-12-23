"""32 像素的成套手工具和单件工具。金属色取自 16 像素原稿，木柄和铁皮固定。"""
from pack_icons32_kit import (IRON, WOOD, bevel, ellipse, fill, line, minus, new, outline, poly, put, ramp, rect,
                              union)


def _haft(img, top, colors=WOOD):
    x, y = top
    bevel(img, poly([(3, 27), (x, y), (x + 2, y + 2), (5, 29), (3, 29)]), colors, 3)


def _head(tile, mask, top=(18, 12), ridge=()):
    c, img = ramp(tile, set(WOOD)), new()
    _haft(img, top)
    bevel(img, mask, c, 3, lambda x, y: -((x - 19) + (y - 10)) / 7)
    if ridge:
        line(img, list(ridge), c[6])
    return outline(img, c[0], c[1])


def sword(tile):
    mask = poly([(9, 19), (23, 5), (30, 2), (27, 9), (13, 23)])
    guard = poly([(5, 17), (8, 15), (17, 24), (15, 27)])
    return _head(tile, union(mask, guard), (9, 21), ((11, 20), (26, 5)))


def spear(tile):
    return _head(tile, poly([(17, 9), (29, 2), (23, 16), (19, 14)]), (18, 12), ((19, 11), (27, 4)))


def knife(tile):
    return _head(tile, poly([(11, 19), (20, 8), (28, 4), (26, 12), (15, 23)]), (11, 19), ((14, 18), (25, 7)))


def cleaver(tile):
    return _head(tile, poly([(11, 13), (21, 3), (29, 11), (19, 21)]), (14, 16), ((21, 5), (27, 11)))


def hammer(tile):
    return _head(tile, poly([(12, 8), (19, 2), (30, 13), (23, 20)]), (18, 12), ((14, 8), (19, 4)))


def mattock(tile):
    mask = poly([(8, 7), (12, 3), (17, 8), (23, 8), (29, 12), (29, 17), (24, 18), (20, 14), (14, 13)])
    return _head(tile, mask, (19, 11), ((17, 10), (27, 13)))


def survey_pick(tile):
    mask = poly([(8, 6), (16, 3), (24, 8), (28, 18), (25, 17), (20, 11), (8, 8)])
    return _head(tile, mask, (19, 11), ((11, 5), (21, 8)))


def sickle(tile):
    mask = minus(ellipse((7, 2, 28, 23)), union(ellipse((5, 6, 23, 24)), rect((0, 13, 16, 31))))
    return _head(tile, mask, (20, 14))


def scoop(tile):
    return _head(tile, ellipse((17, 3, 29, 14)), (18, 12), ((20, 8), (23, 5)))


def saw(tile):
    c, img = ramp(tile, set(WOOD)), new()
    _haft(img, (14, 16))
    disc = union(ellipse((13, 3, 27, 17)), *(rect((x, y, x + 2, y + 2)) for x, y in
                                             ((19, 1), (26, 4), (28, 10), (25, 16), (18, 17), (11, 9), (13, 3))))
    bevel(img, disc, IRON, 4, lambda x, y: -((x - 20) + (y - 10)) / 7)
    bevel(img, ellipse((17, 7, 23, 13)), c, 3)
    put(img, [(19, 9), (20, 9)], c[6])
    return outline(img, IRON[0], IRON[1])


def wrench(tile):
    c, img = ramp(tile), new()
    jaw = minus(ellipse((15, 2, 29, 16)), poly([(22, 9), (24, 0), (32, 8)]))
    ring = minus(ellipse((2, 19, 13, 30)), ellipse((5, 22, 10, 27)))
    bevel(img, union(jaw, ring, poly([(8, 20), (18, 10), (22, 14), (12, 24)])), c, 3,
          lambda x, y: -((x - 16) + (y - 16)) / 10)
    line(img, [(11, 21), (19, 13)], c[6])
    return outline(img, c[0], c[1])


def locator(tile):
    c, img = ramp(tile, set(IRON)), new()
    bevel(img, ellipse((4, 7, 26, 29)), c, 3, lambda x, y: -((x - 15) + (y - 18)) / 8)
    fill(img, ellipse((9, 12, 21, 24)), lambda x, y: IRON[0] if x + y < 33 else IRON[1])
    fill(img, ellipse((13, 16, 17, 20)), lambda x, y: c[6])
    bevel(img, rect((13, 2, 18, 7)), IRON, 4)
    line(img, [(19, 5), (25, 5), (26, 9)], IRON[4], 2)
    put(img, [(11, 13), (12, 12)], c[5])
    return outline(img, IRON[0], IRON[1])


def carry_hook(tile):
    c, img = ramp(tile), new()
    ring = minus(ellipse((8, 14, 24, 30)), union(ellipse((12, 18, 20, 26)), rect((0, 12, 13, 22))))
    bevel(img, union(ring, rect((20, 8, 23, 22)), minus(ellipse((17, 1, 26, 10)), ellipse((20, 4, 23, 7)))), c, 3)
    return outline(img, c[0], c[1])


def watering_can(tile):
    c, img = ramp(tile), new()
    bevel(img, union(rect((10, 13, 23, 27)), ellipse((10, 24, 23, 29))), c, 3, lambda x, y: -(x - 16) / 4)
    bevel(img, ellipse((10, 10, 23, 16)), c, 4)
    fill(img, ellipse((13, 12, 20, 14)), lambda x, y: c[0])
    bevel(img, poly([(10, 19), (3, 12), (6, 10), (11, 16)]), c, 3)
    bevel(img, ellipse((1, 7, 8, 13)), c, 4)
    line(img, [(22, 15), (28, 16), (28, 23), (23, 25)], c[2], 2)
    return outline(img, c[0], c[1])


def basket(tile):
    c, img = ramp(tile), new()
    body = union(poly([(5, 13), (26, 13), (22, 28), (9, 28)]))
    bevel(img, body, c, 3, lambda x, y: (1 if (x // 3 + y // 3) % 2 else -1))
    bevel(img, rect((4, 11, 27, 14)), c, 4)
    line(img, [(8, 11), (10, 5), (15, 3), (20, 5), (23, 11)], c[2], 2)
    return outline(img, c[0], c[1])


def probe_rod(tile):
    c, img = ramp(tile, set(WOOD)), new()
    _haft(img, (20, 10), IRON)
    bevel(img, poly([(20, 7), (27, 3), (29, 5), (25, 12)]), c, 4)
    for x, y in ((9, 21), (12, 18), (15, 15)):
        put(img, [(x, y), (x + 1, y + 1)], c[5])
    return outline(img, IRON[0], IRON[1])


def key(tile):
    c, img = ramp(tile), new()
    ring = minus(ellipse((15, 2, 29, 16)), ellipse((19, 6, 25, 12)))
    stem = poly([(4, 25), (18, 11), (21, 14), (7, 28)])
    teeth = union(poly([(8, 21), (12, 25), (10, 27), (6, 23)]), poly([(13, 16), (17, 20), (15, 22), (11, 18)]))
    bevel(img, union(ring, stem, teeth), c, 3, lambda x, y: -((x - 16) + (y - 16)) / 10)
    put(img, [(19, 4), (20, 4)], c[6])
    return outline(img, c[0], c[1])


def shard(tile):
    c, img = ramp(tile), new()
    bevel(img, poly([(14, 3), (21, 10), (19, 26), (12, 29), (9, 17)]), c, 4, rim=False)
    bevel(img, poly([(14, 3), (15, 17), (12, 29), (9, 17)]), c, 5, rim=False)
    bevel(img, poly([(22, 17), (27, 21), (23, 28), (20, 24)]), c, 3)
    line(img, [(14, 5), (15, 17), (13, 27)], c[6])
    return outline(img, c[0], c[1])


def scanner(tile):
    """手持的扫描和抄录仪：机身、屏幕、两个键。"""
    c, img = ramp(tile, set(IRON)), new()
    bevel(img, rect((5, 7, 25, 28)), IRON, 3, lambda x, y: -((x - 15) + (y - 17)) / 12)
    bevel(img, rect((8, 10, 22, 20)), c, 2, rim=False)
    for y, end in ((13, 19), (15, 16), (17, 20)):
        line(img, [(10, y), (end, y)], c[5])
    bevel(img, rect((9, 23, 12, 25)), c, 4)
    bevel(img, rect((18, 23, 21, 25)), IRON, 4)
    bevel(img, rect((19, 2, 22, 7)), IRON, 4)
    put(img, [(20, 1), (21, 1)], c[6])
    return outline(img, IRON[0], IRON[1])
