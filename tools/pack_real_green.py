"""Plants: turf, the turf hanging over a side, grass tufts and leaves.

Turf, fringe and tufts are gray, the client tints them by biome. Cut-outs are drawn at
twice their size and shrunk, so thin shapes keep their edges."""
import math

import numpy as np
from PIL import Image, ImageDraw

from pack_real_kit import N, fbm, image, noise, rng, surface

SS = 2


def _gray(v):
    v = int(max(0, min(255, v)))
    return (v, v, v, 255)


def _canvas(side):
    color = Image.new("RGBA", (side * SS, side * SS), (0, 0, 0, 0))
    depth = Image.new("L", (side * SS, side * SS), 0)
    return color, ImageDraw.Draw(color), depth, ImageDraw.Draw(depth)


def _shrink(img, side):
    """Halves a cut-out without pulling in the black of clear texels."""
    a = np.asarray(img, float)
    w = a[..., 3:] / 255
    pm = a[..., :3] * w

    def half(v):
        return v.reshape(side, SS, side, SS, -1).mean((1, 3))
    weight = half(w)
    rgb = half(pm) / np.maximum(weight, 1e-6)
    mean = pm.sum((0, 1)) / max(w.sum(), 1)
    rgb = np.where(weight > 0.02, rgb, mean)
    return image(rgb, np.where(weight[..., 0] >= 0.45, 255.0, 0.0))


def _blade(x, y, angle, length, width, curve):
    """Outline of one blade from its root, bending by `curve` radians."""
    left, right, steps = [], [], 7
    for i in range(steps + 1):
        t = i / steps
        half = width / 2 * (1 - t ** 1.6)
        nx, ny = math.cos(angle), math.sin(angle)
        left.append((x - ny * half, y + nx * half))
        right.append((x + ny * half, y - nx * half))
        x, y = x + nx * length / steps, y + ny * length / steps
        angle += curve / steps
    return left + right[::-1]


def turf(seed=601):
    """Seen from above: thousands of small blades lying every way."""
    r = rng(seed)
    soil = fbm(16, seed + 1, 4)
    base = np.asarray(Image.fromarray((96 + soil * 50).astype(np.uint8), "L").resize((N * SS, N * SS)))
    color = Image.fromarray(np.dstack([base] * 3 + [np.full_like(base, 255)]), "RGBA")
    depth = Image.fromarray((base * 0.5).astype(np.uint8), "L")
    draw, deep = ImageDraw.Draw(color), ImageDraw.Draw(depth)
    patch = noise(5, 5, seed + 2)
    count = 4200
    for i in range(count):
        x, y = r.random_sample(2) * N
        up = i / count
        v = 158 + up * 68 + (r.random_sample() - 0.5) * 58 + (patch[int(y), int(x)] - 0.5) * 46
        angle, length = r.random_sample() * 6.283, 7 + r.random_sample() * 9
        curve, width = (r.random_sample() - 0.5) * 1.6, 2.2 + r.random_sample() * 1.6
        for ox in (-N, 0, N):
            for oy in (-N, 0, N):
                if -20 < x + ox < N + 20 and -20 < y + oy < N + 20:
                    shape = _blade((x + ox) * SS, (y + oy) * SS, angle, length * SS, width * SS, curve)
                    draw.polygon(shape, fill=_gray(v))
                    deep.polygon(shape, fill=int(90 + up * 165))
    small = color.resize((N, N), Image.LANCZOS)
    height = np.asarray(depth.resize((N, N), Image.LANCZOS), float) / 255
    return small, surface(0.35 + height * 0.6, 0.12)


def fringe(seed=621):
    """Turf hanging raggedly over the top of a side face."""
    r = rng(seed)
    color, draw, depth, deep = _canvas(N)
    reach = 30 + noise(7, 1, seed + 1)[0] * 40 + noise(29, 1, seed + 2)[0] * 26
    for i in range(1500):
        x = r.random_sample() * N
        top = reach[int(x)]
        y = r.random_sample() * top * 0.72
        v = 205 - y * 0.9 + (r.random_sample() - 0.5) * 70
        angle = math.pi / 2 + (r.random_sample() - 0.5) * 1.3
        length, width = 8 + r.random_sample() * 14, 2.6 + r.random_sample() * 2
        for ox in (-N, 0, N):
            shape = _blade((x + ox) * SS, y * SS - 4, angle, length * SS, width * SS, (r.random_sample() - 0.5))
            draw.polygon(shape, fill=_gray(v))
            deep.polygon(shape, fill=int(150 + 100 * i / 1500))
    lip = [(0, 0)] + [(x * SS, reach[x % N] * 0.45 * SS) for x in range(0, N + 1, 4)] + [(N * SS, 0)]
    under = Image.new("RGBA", color.size, (0, 0, 0, 0))
    ImageDraw.Draw(under).polygon(lip, fill=_gray(150))
    color = Image.alpha_composite(under, color)
    height = np.asarray(depth.resize((N, N), Image.LANCZOS), float) / 255
    return _shrink(color, N), surface(np.maximum(height, 0.55), 0.12)


def tufts(seed=641):
    """Four tufts of fine blades for the ground cover sheet: tall ones above, short below."""
    side, r = N * 2, rng(seed)
    color, draw, _, _ = _canvas(side)
    unit = side / 32
    for row, (base, high) in enumerate(((16, 15.2), (32, 9.0))):
        for half in range(2):
            middle, blades = 8 + 16 * half, []
            for i in range(120):
                s = r.random_sample() * 2 - 1
                tall = high * (0.42 + 0.58 * r.random_sample()) * (1 - 0.35 * s * s)
                blades.append((tall, middle + s * 5.6, s * 0.5 + (r.random_sample() - 0.5) * 0.45, r.random_sample()))
            for tall, x, lean, k in sorted(blades, reverse=True):
                x = max(middle - 6.6, min(middle + 6.6, x))
                curve = lean * 0.9
                if abs(x + math.sin(lean + curve / 2) * tall - middle) > 7.4:
                    curve, lean = -lean * 0.4, lean * 0.4
                pts = _blade(x * unit * SS, base * unit * SS, lean - math.pi / 2, tall * unit * SS,
                             (0.2 + 0.2 * k) * unit * SS, curve)
                v = 120 + k * 80
                draw.polygon(pts, fill=_gray(v))
                n = len(pts) // 2
                for j in range(3, n):  # lighter towards the tip, where light gets in
                    piece = [pts[j - 1], pts[j], pts[-j - 1], pts[-j]]
                    draw.polygon(piece, fill=_gray(v + (j - 2) * 11))
    a = np.asarray(color, float)
    rows = np.arange(side * SS) % (16 * unit * SS) / (16 * unit * SS)  # 0 at a tuft's top, 1 at its root
    a[..., :3] *= (0.45 + 0.55 * np.clip((1 - rows) * 1.8, 0, 1))[:, None, None]
    img = _shrink(Image.fromarray(a.astype(np.uint8), "RGBA"), side)
    return img, surface(np.ones((side, side)), 0.1)


def _leaf(draw, deep, x, y, angle, length, width, value, level):
    dx, dy = math.cos(angle), math.sin(angle)
    pts = []
    for side in (1, -1):
        ts = [i / 8 for i in range(9)]
        for t in (ts if side == 1 else ts[::-1]):
            half = side * width * math.sin(math.pi * t ** 0.85) * 0.5
            pts.append((x + dx * length * t - dy * half, y + dy * length * t + dx * half))
    draw.polygon(pts[:9] + pts[9:], fill=_gray(value))
    draw.polygon(pts[:9], fill=_gray(value + 22))  # one half of the blade catches more light
    draw.line([(x, y), (x + dx * length * 0.85, y + dy * length * 0.85)], fill=_gray(value + 40), width=SS)
    deep.polygon(pts, fill=level)


def leaf_face(count, long, seed, lift=0, tile=True, side=N, broad=0.52):
    """Small leaves on thin twigs. `tile` wraps them for a block face; otherwise they form a
    round clump inside the sheet."""
    r = rng(seed)
    color, draw, depth, deep = _canvas(side)
    spots = []
    for i in range(count):
        if tile:
            x, y = r.random_sample(2) * side
        else:
            d, a = math.sqrt(r.random_sample()) * side * 0.36, r.random_sample() * 6.283
            x, y = side / 2 + d * math.cos(a), side / 2 + d * math.sin(a)
        spots.append((x, y, r.random_sample() * 6.283, long * (0.7 + 0.6 * r.random_sample()), r.random_sample()))
    for i, (x, y, angle, length, k) in enumerate(spots):
        up = i / count
        if i % 14 == 0:
            for ox in (-side, 0, side) if tile else (0,):
                for oy in (-side, 0, side) if tile else (0,):
                    ex, ey = x + math.cos(angle + 2) * long * 2.4, y + math.sin(angle + 2) * long * 2.4
                    draw.line([((x + ox) * SS, (y + oy) * SS), ((ex + ox) * SS, (ey + oy) * SS)], fill=_gray(70), width=2 * SS)
        value = 92 + up * 100 + (k - 0.5) * 56 + lift
        for ox in (-side, 0, side) if tile else (0,):
            for oy in (-side, 0, side) if tile else (0,):
                if -long * 2 < x + ox < side + long * 2 and -long * 2 < y + oy < side + long * 2:
                    _leaf(draw, deep, (x + ox) * SS, (y + oy) * SS, angle, length * SS, length * broad * SS,
                          value, int(70 + up * 185))
    height = np.asarray(depth.resize((side, side), Image.LANCZOS), float) / 255
    return _shrink(color, side), surface(0.2 + height * 0.8, 0.3)
