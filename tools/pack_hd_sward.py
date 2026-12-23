"""Grass cards grown from the pixel tiles: every blade runs from the ground to its pixel, so nothing floats."""
import numpy as np
from PIL import Image, ImageDraw

from pack_real_kit import rng

CELL = 32  # pixels of one clump in the 32 px sheet, which holds two by two of them


def _filled(rgb, seen):
    """Clear pixels borrow the color next to them, for the blade parts that pass over them."""
    rgb, seen = rgb.copy(), seen.copy()
    while seen.any() and not seen.all():
        for shift in ((1, 0), (1, 1), (-1, 1), (-1, 0)):
            take = ~seen & np.roll(seen, *shift)
            rgb[take] = np.roll(rgb, *shift)[take]
            seen |= take
    return rgb


def blades(base, scale, seed):
    """Colors, coverage (0 or 255) and tone of a sheet `scale` times the size of `base` (h, w, rgba)."""
    seen = base[..., 3] > 7
    size = CELL * scale
    cover = Image.new("L", (base.shape[1] * scale, base.shape[0] * scale), 0)
    tone = Image.new("F", cover.size, 1.0)
    random = rng(seed)
    for top in range(0, base.shape[0], CELL):
        for left in range(0, base.shape[1], CELL):
            cell = seen[top:top + CELL, left:left + CELL]
            solid, shade = Image.new("L", (size, size), 0), Image.new("F", (size, size), 1.0)
            pens = ImageDraw.Draw(solid), ImageDraw.Draw(shade)
            inner = cell.copy()
            for shift, axis in ((1, 0), (-1, 0), (1, 1), (-1, 1)):
                inner &= np.roll(cell, shift, axis)
            for y, x in zip(*np.nonzero(inner)):
                pens[0].rectangle([x * scale, y * scale, (x + 1) * scale - 1, (y + 1) * scale - 1], 255)
            edges = list(zip(*np.nonzero(cell & ~inner)))
            random.shuffle(edges)
            for y, x in edges:
                end = np.array([(x + 0.5) * scale, (y + 0.5) * scale])
                root = np.array([size / 2 + (end[0] - size / 2) * 0.55, size - 1.0])
                bend = np.array([root[0], (end[1] + size) / 2])
                t = np.linspace(0, 1, 16)[:, None]
                path = (1 - t) ** 2 * root + 2 * (1 - t) * t * bend + t * t * end
                wide = scale * (1.2 - 0.4 * t[:, 0])
                along = np.gradient(path, axis=0)
                side = np.stack([-along[:, 1], along[:, 0]], 1) / np.maximum(np.linalg.norm(along, axis=1), 1e-6)[:, None]
                reach = path[-1] - path[-2]
                tip = end + reach / max(np.linalg.norm(reach), 1e-6) * scale * 1.5
                left_side, right_side = path + side * wide[:, None] / 2, path - side * wide[:, None] / 2
                outline = [tuple(p) for p in np.vstack([left_side, tip, right_side[::-1]])]
                light = float(random.uniform(0.86, 1.14))
                pens[0].polygon(outline, 255)
                pens[1].polygon(outline, light)
                pens[1].line([tuple(p) for p in left_side], light * 0.78, max(1, scale // 5))
                pens[1].line([tuple(p) for p in path], light * 1.1, max(1, scale // 6))
            cover.paste(solid, (left * scale, top * scale))
            tone.paste(shade, (left * scale, top * scale))
    color = np.repeat(np.repeat(_filled(base[..., :3], seen), scale, 0), scale, 1)
    return color, np.asarray(cover, float), np.asarray(tone, float)
