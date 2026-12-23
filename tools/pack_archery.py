"""画弓、弩和三种箭的图标（自绘，16×16）。由 pack_items 调用。"""
from PIL import Image

WOOD, DARK, CORD = (138, 98, 52), (92, 64, 34), (214, 218, 222)


def put(im, x, y, c):
    im.putpixel((x, y), c + (255,))


def bow():
    im = Image.new("RGBA", (16, 16))
    for x, y in [(2, 13), (2, 12), (2, 11), (2, 10), (3, 9), (3, 8), (3, 7), (4, 6), (4, 5), (5, 4),
                 (6, 4), (7, 3), (8, 3), (9, 3), (10, 2), (11, 2), (12, 2), (13, 2)]:
        put(im, x, y, WOOD)
        put(im, x + 1, y, DARK)
    for i in range(12):
        put(im, 2 + i, 13 - i, CORD)
    return im


def crossbow():
    im = Image.new("RGBA", (16, 16))
    for i in range(10):
        put(im, 3 + i, 12 - i, WOOD)
        put(im, 4 + i, 12 - i, DARK)
    for x, y in [(4, 3), (5, 2), (6, 2), (7, 2), (8, 2), (9, 2), (13, 7), (13, 8), (13, 9),
                 (12, 10), (12, 11)]:
        put(im, x, y, (150, 156, 164))
    for x, y in [(5, 4), (6, 5), (7, 6), (8, 7), (9, 8), (10, 9), (11, 10)]:
        put(im, x, y, CORD)
    return im


def arrow(head):
    im = Image.new("RGBA", (16, 16))
    for i in range(9):
        put(im, 4 + i, 11 - i, WOOD)
    for x, y in [(12, 2), (13, 2), (13, 3), (12, 3), (11, 2), (13, 4)]:
        put(im, x, y, head)
    for x, y in [(2, 11), (3, 11), (3, 12), (4, 12), (4, 13), (2, 10), (5, 13)]:
        put(im, x, y, (226, 228, 232))
    return im


def archery_icons():
    return {"bow": bow(), "crossbow": crossbow(), "arrow_flint": arrow((92, 96, 102)),
            "arrow_bronze": arrow((206, 138, 70)), "arrow_steel": arrow((196, 204, 214))}
