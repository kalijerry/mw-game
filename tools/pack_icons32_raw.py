"""32 像素的原料和早期物品：煤、原矿、颗粒料、电路板、船、剪刀、木棍、连杆。"""
from pack_icons32_kit import (IRON, WOOD, bevel, ellipse, fill, line, luma, minus, new, outline, pick, poly, put,
                              ramp, ramp_of, rect, union)


def lump(tile):
    c, img = ramp(tile), new()
    body = poly([(10, 5), (21, 4), (28, 11), (27, 21), (19, 27), (9, 26), (3, 18), (5, 10)])
    bevel(img, body, c, 3, lambda x, y: -((x - 14) + (y - 14)) / 8)
    for facet in ([(10, 6), (14, 13), (5, 17)], [(14, 13), (23, 11), (21, 5)], [(14, 13), (19, 21), (27, 20)],
                  [(19, 21), (12, 25)]):
        line(img, facet, c[1])
    put(img, [(9, 10), (10, 9), (10, 10), (17, 8), (18, 8)], c[6])
    return outline(img, c[0], c[1])


def ore(tile):
    """原矿：灰白石头里嵌着几块矿色。"""
    stone = ramp_of("2a2a30 45454e 62626c 7f7f89 9c9ca5 bbbbc2 d8d8dd")
    c = ramp(tile, {p for p in tile.getdata() if max(p[:3]) - min(p[:3]) <= 28})
    img = new()
    body = poly([(9, 6), (20, 4), (28, 12), (26, 23), (17, 28), (7, 25), (3, 16)])
    bevel(img, body, stone, 3, lambda x, y: -((x - 14) + (y - 14)) / 9)
    for points in (((9, 10), (14, 8), (15, 13), (10, 14)), ((19, 11), (24, 13), (22, 18), (18, 16)),
                   ((8, 18), (13, 18), (14, 23), (9, 22)), ((17, 21), (21, 20), (22, 24), (18, 25))):
        gem = poly(list(points))
        bevel(img, gem, c, 4, rim=False)
        put(img, [(points[0][0] + 1, points[0][1])], c[6])
    return outline(img, stone[0], stone[1])


def pellets(tile):
    """塑料、树脂、橡胶、玻璃、硅的颗粒和碎料：一小堆分得开的粒。"""
    c, img = ramp(tile), new()
    out = img
    for x, y in ((12, 10), (19, 14), (7, 17), (14, 19), (23, 21), (4, 23), (11, 25), (18, 24)):
        one = new()
        bevel(one, poly([(x + 2, y - 3), (x + 6, y - 1), (x + 5, y + 3), (x + 1, y + 4), (x - 1, y)]), c, 3, rim=False)
        put(one, [(x + 2, y - 1)], c[6])
        out.alpha_composite(outline(one, c[0], c[1]))
    return out


def circuit(tile):
    green = ramp_of("0c241c 143d2f 1f6149 2e8765 4ab386 7fd4a8")
    gold = ramp_of("472c08 7d5012 b57d1e e0ab2d f5cf4c fae17d fff6c4")
    img = new()
    bevel(img, rect((3, 3, 28, 24)), green, 2, lambda x, y: -((x - 15) + (y - 13)) / 20)
    for path in ([(5, 8), (8, 8), (10, 10)], [(5, 16), (7, 16), (9, 14)], [(5, 21), (11, 21), (13, 19)],
                 [(26, 12), (23, 12), (21, 14)], [(26, 20), (22, 20), (19, 17)]):
        line(img, path, green[4])
        put(img, [path[0]], gold[4])
    for i in (11, 14, 17, 20):
        put(img, [(i, 6), (i, 7)], IRON[5])
        put(img, [(i, 20), (i, 21)], IRON[3])
        put(img, [(8, i - 2), (9, i - 2)], IRON[5])
        put(img, [(22, i - 2), (23, i - 2)], IRON[3])
    bevel(img, rect((10, 8, 21, 19)), ramp_of("10131a 181d26 222a37 2d3647 3d485e 4e5b73"), 2)
    put(img, [(12, 10), (13, 10), (12, 11)], IRON[3])
    line(img, [(14, 15), (18, 15)], IRON[2])
    for i in range(6):
        bevel(img, rect((5 + i * 4, 25, 7 + i * 4, 28)), gold, 4)
    return outline(img, green[0], green[0])


def boat(tile):
    c, img = ramp(tile), new()
    hull = poly([(2, 18), (9, 9), (23, 5), (30, 9), (27, 18), (15, 27), (5, 26)])
    bevel(img, hull, c, 3, lambda x, y: -((x - 16) + (y - 16)) / 10)
    inner = poly([(6, 17), (11, 11), (22, 8), (27, 10), (23, 15), (13, 20), (7, 20)])
    fill(img, inner, lambda x, y: c[1] if x + y < 30 else c[2])
    for x in (12, 19):
        bevel(img, poly([(x, 11), (x + 3, 10), (x + 5, 17), (x + 2, 18)]), c, 4, rim=False)
    line(img, [(3, 20), (15, 23), (29, 10)], c[5])
    return outline(img, c[0], c[1])


def shears(tile):
    img = new()
    for blade, ring in (([(12, 17), (27, 3), (29, 6), (16, 20)], (3, 17, 13, 27)),
                        ([(9, 12), (24, 25), (27, 23), (14, 9)], (3, 3, 13, 13))):
        bevel(img, poly(blade), IRON, 4)
        bevel(img, minus(ellipse(ring), ellipse((ring[0] + 3, ring[1] + 3, ring[2] - 3, ring[3] - 3))), IRON, 3)
    bevel(img, ellipse((13, 13, 17, 17)), IRON, 5)
    return outline(img, IRON[0], IRON[1])


def stick(tile):
    img = new()
    body = union(poly([(3, 25), (25, 3), (29, 7), (7, 29)]), ellipse((2, 23, 8, 29)))
    bevel(img, body, WOOD, 3, lambda x, y: -(x + y - 32) / 2.5, rim=False)
    for x, y in ((9, 22), (10, 21), (17, 14), (18, 13)):
        put(img, [(x, y)], WOOD[1])
    bevel(img, ellipse((24, 3, 29, 8)), WOOD, 4)
    return outline(img, WOOD[0], WOOD[1])


def linkage(tile):
    c, img = ramp(tile), new()
    bevel(img, poly([(8, 20), (20, 8), (24, 12), (12, 24)]), c, 3, lambda x, y: -(x + y - 32) / 3)
    for box in ((3, 17, 15, 29), (17, 3, 29, 15)):
        bevel(img, ellipse(box), c, 3, lambda x, y: -((x - box[0]) + (y - box[1]) - 12) / 5)
        fill(img, ellipse((box[0] + 4, box[1] + 4, box[2] - 4, box[3] - 4)), lambda x, y: c[0])
    return outline(img, c[0], c[1])
