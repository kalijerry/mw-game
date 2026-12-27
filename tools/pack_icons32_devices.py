"""32 像素的库网数字件：外壳按原稿剪影重新倒角、开槽、打螺钉；中间的标记照原稿放大后压进面板。"""
from collections import Counter

from PIL import Image

from pack_icons32_kit import bevel, fill, inside, new, outline, points, put, ramp_of, luma

STEEL = ramp_of("1b2130 2b3447 414d65 5a6b86 7f8ea6 a8b7cc dce5f0")


def _near(a, b):
    return max(abs(x - y) for x, y in zip(a[:3], b[:3]))


def _double(mask):
    """16 像素蒙版放到 32，并削掉放大出来的直角，让外缘圆一些。"""
    big = mask.resize((32, 32), Image.NEAREST)
    out = big.copy()
    for x, y in points(big):
        for dx, dy in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
            if not inside(big, x + dx, y) and not inside(big, x, y + dy):
                out.putpixel((x, y), 0)
    return out


def _erode(mask, steps):
    """蒙版从边上收进 `steps` 像素。"""
    for _ in range(steps):
        out = mask.copy()
        for x, y in points(mask):
            if not all(inside(mask, x + dx, y + dy) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                out.putpixel((x, y), 0)
        mask = out
    return mask


def _body_ramp(tile):
    """外壳颜色：贴着剪影内侧一圈里最常见的几种，按亮度排成 7 级。"""
    alpha = tile.getchannel("A")
    ring = [tile.getpixel((x, y)) for y in range(16) for x in range(16)
            if alpha.getpixel((x, y)) and any(not (0 <= x + dx < 16 and 0 <= y + dy < 16 and alpha.getpixel((x + dx, y + dy)))
                                               for dx, dy in ((2, 0), (-2, 0), (0, 2), (0, -2)))]
    common = sorted((c for c, _ in Counter(ring).most_common(7)), key=lambda c: (luma(c), c))
    if len(common) < 4:
        return STEEL
    return [common[round(i * (len(common) - 1) / 6)] for i in range(7)]


def device(tile):
    c = _body_ramp(tile)
    alpha = tile.getchannel("A").point(lambda a: 255 if a else 0)
    body = _double(alpha)
    img = new()
    bevel(img, body, c, 3, lambda x, y: -((x - 14) + (y - 14)) / 13)
    face = _erode(body, 4)
    for x, y in points(face):
        edge = not inside(face, x - 1, y) or not inside(face, x, y - 1)
        far = not inside(face, x + 1, y) or not inside(face, x, y + 1)
        img.putpixel((x, y), c[1] if edge else c[5] if far else c[2])
    # 标记：原稿中间和面板底色、外壳高光不一样的像素，细节全部保留。
    inner = _erode(Image.frombytes("L", (16, 16), alpha.tobytes()), 2)
    spots = [(x, y) for y in range(16) for x in range(16) if inner.getpixel((x, y))]
    # 细杆一类的剪影往里收两格就没有面板了，留空标记。
    panel = Counter(tile.getpixel(s) for s in spots).most_common(1)[0][0] if spots else None
    emblem = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for x, y in spots:
        p = tile.getpixel((x, y))
        colorful = max(p[:3]) - min(p[:3]) > 70
        deep = 3 <= x <= 12 and 3 <= y <= 12
        if colorful or deep and _near(p, panel) > 30:
            emblem.putpixel((x, y), p)
    big = _double(emblem.getchannel("A").point(lambda a: 255 if a else 0))
    for x, y in points(big):
        if inside(body, x + 1, y + 1) and not inside(big, x + 1, y + 1):
            img.putpixel((x + 1, y + 1), c[0])
    fill(img, big, lambda x, y: emblem.getpixel((x // 2, y // 2)))
    for x, y in points(big):
        if not inside(big, x - 1, y) and not inside(big, x, y - 1):
            base = img.getpixel((x, y))
            img.putpixel((x, y), tuple(min(255, v + 60) for v in base[:3]) + (255,))
    box = body.getbbox()
    if box and box[2] - box[0] >= 22 and box[3] - box[1] >= 22:  # 四角螺钉
        left, top, right, bottom = box
        for x, y in ((left + 2, top + 2), (right - 4, top + 2), (left + 2, bottom - 4), (right - 4, bottom - 4)):
            if not inside(face, x, y) and inside(_erode(body, 1), x + 1, y + 1):
                put(img, [(x, y)], c[6])
                put(img, [(x + 1, y), (x, y + 1)], c[4])
                put(img, [(x + 1, y + 1)], c[0])
    return outline(img, c[0], c[1])
