"""Pixel-art primitives and 「暮锻曜仪」 dark/light palettes for default GUI skin.

All drawing operates on exact integer RGBA pixels (no anti-aliasing or blur) and
upscales cleanly via `Image.NEAREST`, ensuring crisp pixel art and 100% bit-exact
determinism across Pillow versions and operating systems.
"""
from PIL import Image

from pack_palette import h, rgb


def rgba(hex_color, alpha=255):
    c = rgb(hex_color)
    return (c[0], c[1], c[2], alpha)


# 暗色默认「暮锻」色板（对齐 mw-ui ThemeTokens::DARK，保证文字对比度 >= 4.5:1）
D = {
    "out": rgba("#0a0f13"),
    "edge": rgba("#0e1418"),
    "rec": rgba("#10171d"),
    "rec_in": rgba("#0b1116"),
    "base": rgba("#172027"),
    "base_hi": rgba("#1e2932"),
    "base_lo": rgba("#131b21"),
    "cons": rgba("#1c232a"),
    "cons_hi": rgba("#232c34"),
    "cons_lo": rgba("#161d23"),
    "elev": rgba("#232f39"),
    "elev_hi": rgba("#2d3c49"),
    "elev_lo": rgba("#1b252d"),
    "sub": rgba("#26333d"),
    "mid": rgba("#334452"),
    "lit": rgba("#4e6577"),
    "spec": rgba("#7490a4"),
    "dis_bg": rgba("#1c2329"),
    "dis_hi": rgba("#29333b"),
    "dis_lo": rgba("#141a1f"),
    "tip": rgba("#0d1318", 246),
    "hud": rgba("#141c22", 204),
    "cockpit": rgba("#131c23", 208),
    "menu": rgba("#162028", 240),
    "toast": rgba("#1d2730", 244),
    "card": rgba("#172129", 236),
    "map": rgba("#131b22", 224),
    "wood_dk": rgba("#241a14"),
    "wood_mid": rgba("#3e2c21"),
    "wood_hi": rgba("#5d4332"),
    "wood_bg": rgba("#1a1c1f"),
    "ench_dk": rgba("#201736"),
    "ench_mid": rgba("#483375"),
    "ench_hi": rgba("#ac90f2"),
    "ench_gl": rgba("#d6c4ff"),
    "ench_bg": rgba("#171724"),
    "forge_dk": rgba("#331510"),
    "forge_mid": rgba("#7a2e1d"),
    "forge_hi": rgba("#d45c30"),
    "forge_gl": rgba("#f5a65b"),
    "forge_bg": rgba("#1c1819"),
}

# 暖铜强调与六大功能语义色阶
CU = (rgba("#4a260e"), rgba("#8c5120"), rgba("#c46e2b"), rgba("#e48b3c"), rgba("#f5b96e"), rgba("#ffe2ad"))
DNG = (rgba("#3d1216"), rgba("#7a2226"), rgba("#b8363a"), rgba("#e05252"), rgba("#f7928e"))
PWR = (rgba("#5c4210"), rgba("#9e741c"), rgba("#e8b93c"), rgba("#ffe07a"))
LOG = (rgba("#184228"), rgba("#2f7d47"), rgba("#5ac278"), rgba("#a0edb5"))
FLU = (rgba("#143654"), rgba("#2868a0"), rgba("#4aa3e8"), rgba("#92d2ff"))
PRC = (rgba("#10404a"), rgba("#1c8391"), rgba("#35d2e0"), rgba("#94f4fc"))
VLT = (rgba("#302154"), rgba("#6346a3"), rgba("#ac90f2"), rgba("#d8c8ff"))

# 浅色变体「瓷昼」色板（对齐 ThemeTokens::LIGHT，暗墨 #1d242b 对比度 >= 10:1）
L = {
    "out": rgba("#787266"),
    "edge": rgba("#a49e91"),
    "sub": rgba("#c4bfb3"),
    "rec": rgba("#d7d3c9"),
    "rec_in": rgba("#c3beb2"),
    "base": rgba("#e8e5de"),
    "base_hi": rgba("#efeCE6"),
    "base_lo": rgba("#dfdbd2"),
    "cons": rgba("#e2dfd7"),
    "cons_hi": rgba("#eae7e0"),
    "cons_lo": rgba("#d6d2c9"),
    "elev": rgba("#f4f2ec"),
    "elev_hi": rgba("#fbfaf7"),
    "elev_lo": rgba("#e3dfd6"),
    "lit": rgba("#ffffff"),
    "shad": rgba("#bdb7aa"),
    "dis_bg": rgba("#dcd9d2"),
    "dis_hi": rgba("#e8e5de"),
    "dis_lo": rgba("#c7c3ba"),
    "tip": rgba("#f5f3ed", 248),
    "hud": rgba("#f2f0ea", 220),
    "cockpit": rgba("#eae7e0", 214),
    "menu": rgba("#ece9e2", 244),
    "toast": rgba("#f4f2ec", 246),
    "card": rgba("#efede7", 240),
    "map": rgba("#ebe8e1", 232),
    "cu_dk": rgba("#6b3308"),
    "cu": rgba("#9a4d10"),
    "cu_hi": rgba("#c9732a"),
    "cu_gl": rgba("#e8a864"),
    "wood_dk": rgba("#785e4b"),
    "wood_hi": rgba("#b59880"),
    "ench_dk": rgba("#593f94"),
    "ench_hi": rgba("#9c82d8"),
    "forge_dk": rgba("#8c3820"),
    "forge_hi": rgba("#cf6a42"),
    "dng_dk": rgba("#852222"),
    "dng": rgba("#bd3232"),
    "dng_hi": rgba("#e05a5a"),
    "dng_bg": rgba("#f2dcdc"),
}


def img_new(w, hgt, fill=(0, 0, 0, 0)):
    return Image.new("RGBA", (w, hgt), fill)


def scale_px(img, k):
    return img if k == 1 else img.resize((img.width * k, img.height * k), Image.NEAREST)


def px(img, x, y, col):
    if 0 <= x < img.width and 0 <= y < img.height:
        img.putpixel((x, y), col)


def fill_rect(img, x0, y0, x1, y1, col):
    w, hgt = img.size
    a, b = max(0, x0), max(0, y0)
    c, d = min(w, x1), min(hgt, y1)
    for y in range(b, d):
        for x in range(a, c):
            img.putpixel((x, y), col)


def stroke_rect(img, x0, y0, x1, y1, col):
    fill_rect(img, x0, y0, x1, y0 + 1, col)
    fill_rect(img, x0, y1 - 1, x1, y1, col)
    fill_rect(img, x0, y0, x0 + 1, y1, col)
    fill_rect(img, x1 - 1, y0, x1, y1, col)


def chamfer_corners(img, col=(0, 0, 0, 0)):
    w, hgt = img.size
    for x, y in ((0, 0), (w - 1, 0), (0, hgt - 1), (w - 1, hgt - 1)):
        px(img, x, y, col)


def bevel_box(w, hgt, fill, out, hi, lo, notch=True, spec=None, inner_rim=None):
    """Crisp pixel-art beveled box with 45-degree top-left light source."""
    img = img_new(w, hgt)
    fill_rect(img, 0, 0, w, hgt, out)
    fill_rect(img, 1, 1, w - 1, hgt - 1, fill)
    fill_rect(img, 1, 1, w - 1, 2, hi)
    fill_rect(img, 1, 1, 2, hgt - 1, hi)
    fill_rect(img, 1, hgt - 2, w - 1, hgt - 1, lo)
    fill_rect(img, w - 2, 1, w - 1, hgt - 1, lo)
    if spec is not None:
        px(img, 1, 1, spec)
    if inner_rim is not None and w >= 6 and hgt >= 6:
        stroke_rect(img, 2, 2, w - 2, hgt - 2, inner_rim)
    if notch:
        chamfer_corners(img)
        for x, y in ((1, 1), (w - 2, 1), (1, hgt - 2), (w - 2, hgt - 2)):
            px(img, x, y, out)
        if spec is not None:
            px(img, 2, 1, spec)
            px(img, 1, 2, spec)
    return img


def grain_interior(img, x0, y0, x1, y1, hi, lo, seed=17, hi_th=0.90, lo_th=0.10):
    """Subtle deterministic mineral/porcelain texture inside the stretchable core."""
    for y in range(y0, y1):
        for x in range(x0, x1):
            v = h(x, y, seed)
            if v > hi_th:
                px(img, x, y, hi)
            elif v < lo_th:
                px(img, x, y, lo)


def corner_clasps(img, c_hi, c_mid, c_dk, inset=2):
    """Forged corner clasps + rivets placed inside the 9-slice corner budget."""
    w, hgt = img.size
    for sx, sy in ((0, 0), (1, 0), (0, 1), (1, 1)):
        cx = inset if sx == 0 else w - 1 - inset
        cy = inset if sy == 0 else hgt - 1 - inset
        dx = 1 if sx == 0 else -1
        dy = 1 if sy == 0 else -1
        px(img, cx, cy, c_hi if (sx == 0 and sy == 0) else c_mid)
        px(img, cx + dx, cy, c_mid if sy == 0 else c_dk)
        px(img, cx, cy + dy, c_mid if sx == 0 else c_dk)
        px(img, cx + dx, cy + dy, c_dk)


def draw_matrix(rows, palette, k=1):
    """Renders an ASCII pixel matrix using palette dict ('.' or ' ' is transparent)."""
    hgt = len(rows)
    w = len(rows[0]) if hgt else 0
    img = img_new(w, hgt)
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            col = palette.get(ch)
            if col is not None:
                img.putpixel((x, y), col)
    return scale_px(img, k)
