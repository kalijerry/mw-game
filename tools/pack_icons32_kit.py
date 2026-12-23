"""32 像素图标的画笔：蒙版、斜面上色、描边，以及从 16 像素原稿取色。"""
from PIL import Image, ImageChops, ImageDraw

SIZE = 32


def rgb(text):
    return tuple(int(text[i:i + 2], 16) for i in (0, 2, 4)) + (255,)


def ramp_of(text):
    return [rgb(t) for t in text.split()]


IRON = ramp_of("222836 384254 58657a 7f8ea6 a8b7cc d2dde9 edf4fa")
WOOD = ramp_of("2b1910 472a19 6e4328 945e39 b88052 d4a070")


def luma(c):
    return 3 * c[0] + 6 * c[1] + c[2]


def ramp(tile, skip=()):
    """原稿里（`skip` 之外）的颜色按亮度排好，重新取成 7 级。"""
    cols = sorted({p for p in tile.getdata() if p[3] and p not in skip}, key=lambda c: (luma(c), c)) or IRON
    out = []
    for i in range(7):
        t = i * (len(cols) - 1) / 6
        a, b, f = cols[int(t)], cols[min(len(cols) - 1, int(t) + 1)], t - int(t)
        out.append(tuple(round(x + (y - x) * f) for x, y in zip(a, b)))
    return out


def new():
    return Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))


def _mask(draw):
    m = Image.new("L", (SIZE, SIZE), 0)
    draw(ImageDraw.Draw(m))
    return m


def poly(points):
    return _mask(lambda d: d.polygon(points, fill=255, outline=255))


def ellipse(box):
    return _mask(lambda d: d.ellipse(box, fill=255))


def rect(box):
    return _mask(lambda d: d.rectangle(box, fill=255))


def union(*masks):
    out = masks[0]
    for m in masks[1:]:
        out = ImageChops.lighter(out, m)
    return out


def minus(a, b):
    return ImageChops.subtract(a, b)


def inside(m, x, y):
    return 0 <= x < m.width and 0 <= y < m.height and m.getpixel((x, y)) > 0


def points(m):
    return [(x, y) for y in range(m.height) for x in range(m.width) if m.getpixel((x, y))]


def fill(img, m, color):
    """`color(x, y)` 给蒙版里的每个像素上色。"""
    for x, y in points(m):
        img.putpixel((x, y), color(x, y))


def pick(colors, level):
    return colors[max(0, min(len(colors) - 1, round(level)))]


def bevel(img, m, colors, base, grad=None, rim=True):
    """底色加渐变；左上边提亮两级，右下边压暗两级。"""
    def color(x, y):
        level = base + (grad(x, y) if grad else 0)
        if not inside(m, x - 1, y) or not inside(m, x, y - 1):
            level += 2
        elif rim and (not inside(m, x - 2, y) or not inside(m, x, y - 2)):
            level += 1
        if not inside(m, x + 1, y) or not inside(m, x, y + 1):
            level -= 2
        elif not inside(m, x + 2, y) or not inside(m, x, y + 2):
            level -= 1
        return pick(colors, level)
    fill(img, m, color)


def put(img, spots, color):
    for spot in spots:
        img.putpixel(spot, color)


def line(img, path, color, width=1):
    ImageDraw.Draw(img).line(path, fill=color, width=width)


def outline(img, dark, soft):
    """一圈描边：背光的右下用 `dark`，受光的左上用 `soft`。"""
    alpha, out = img.getchannel("A"), img.copy()
    for y in range(SIZE):
        for x in range(SIZE):
            if alpha.getpixel((x, y)):
                continue
            near = {(dx, dy) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)) if inside(alpha, x + dx, y + dy)}
            if near:
                lit = near & {(1, 0), (0, 1)} and not near & {(-1, 0), (0, -1)}
                out.putpixel((x, y), soft if lit else dark)
    return out
