"""真空管图标：和 pack_icon_kit 同一套画法，单独成文件。"""
from pack_canvas import Canvas
from pack_palette import RAMPS


def vacuum_tube(size):
    """真空管：浅蓝玻璃泡里立着铜灯丝和一片屏极，下面是铜帽底座和两根引脚。"""
    r, w = RAMPS["iron"], RAMPS["amber"]
    c = Canvas(size)
    glass, shine = "#bcdce8", "#ecfaff"
    c.poly([(4, 11), (4, 4), (6, 1.5), (10, 1.5), (12, 4), (12, 11)], r[0])
    c.poly([(5, 11), (5, 4.4), (6.4, 2.5), (9.6, 2.5), (11, 4.4), (11, 11)], glass)
    c.rect(6, 4, 7, 8, shine)
    c.rect(7.5, 5, 8.5, 11, w[2])
    c.rect(7, 4.5, 10, 5.5, w[3])
    c.rect(9, 6, 10, 11, r[2])
    c.rect(4, 10.5, 12, 13, r[0])
    c.rect(5, 11, 11, 12.4, w[1])
    for x in (6, 9):
        c.rect(x, 13, x + 1, 15, r[0])
    return c.image()
