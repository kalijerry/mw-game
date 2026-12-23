"""Ground cover above the turf: the tall two-block tuft and the flower spikes."""
import math

import numpy as np
from PIL import Image

from pack_real_green import SS, _blade, _canvas, _gray, _shrink
from pack_real_kit import N, rng, surface

SIDE = N * 2
LEAF = (86, 116, 50)


def _rooted(color):
    """Darkens the blades towards the ground."""
    a = np.asarray(color, float)
    down = np.linspace(0, 1, a.shape[0])
    a[..., :3] *= (0.42 + 0.58 * np.clip((1 - down) * 2.2, 0, 1))[:, None, None]
    return _shrink(Image.fromarray(a.astype(np.uint8), "RGBA"), SIDE), surface(np.ones((SIDE, SIDE)), 0.1)


def _blades(draw, seed, count, high, spread, fill):
    """Fine blades from the foot of the sheet, leaning outwards, inside its width."""
    r = rng(seed)
    found = []
    for _ in range(count):
        s = r.random_sample() * 2 - 1
        tall = SIDE * high * (0.4 + 0.6 * r.random_sample()) * (1 - 0.3 * s * s)
        found.append((tall, SIDE / 2 + s * SIDE * spread, s * 0.45 + (r.random_sample() - 0.5) * 0.4, r.random_sample()))
    for tall, x, lean, k in sorted(found, reverse=True):
        curve = lean * 0.9
        if abs(x + math.sin(lean + curve / 2) * tall - SIDE / 2) > SIDE * 0.47:
            curve, lean = -lean * 0.4, lean * 0.4
        pts = _blade(x * SS, SIDE * SS, lean - math.pi / 2, tall * SS, (3.5 + 3.5 * k) * SS, curve)
        draw.polygon(pts, fill=fill(k))
        n = len(pts) // 2
        for j in range(3, n):  # lighter towards the tip
            draw.polygon([pts[j - 1], pts[j], pts[-j - 1], pts[-j]], fill=fill(k + (j - 2) * 0.1))


def tall(seed=661):
    """One broad gray tuft filling the sheet, tinted by the client."""
    color, draw, _, _ = _canvas(SIDE)
    _blades(draw, seed, 260, 0.97, 0.24, lambda k: _gray(112 + k * 90))
    return _rooted(color)


def spikes(head, seed=681):
    """Flower stalks above a skirt of leaves, their heads made of many small florets."""
    color, draw, _, _ = _canvas(SIDE)
    r = rng(seed)

    def shade(base, k):
        return tuple(int(min(255, c * (0.7 + 0.45 * k))) for c in base) + (255,)
    _blades(draw, seed + 1, 150, 0.45, 0.4, lambda k: shade(LEAF, k))
    for i in range(9):
        x = SIDE * (0.08 + 0.105 * i + (r.random_sample() - 0.5) * 0.05)
        top = SIDE * (0.04 + r.random_sample() * 0.3)
        lean = (x - SIDE / 2) * 0.12
        draw.line([((x - lean) * SS, SIDE * SS), (x * SS, (top + 20) * SS)], fill=shade(LEAF, 0.5), width=5 * SS)
        length = SIDE * (0.2 + r.random_sample() * 0.1)
        for j in range(70):
            t = r.random_sample()
            wide = 17 * math.sin(math.pi * (0.12 + 0.8 * t))
            px, py = x + (r.random_sample() * 2 - 1) * wide - lean * t * 0.2, top + t * length
            size = 4 + r.random_sample() * 4
            draw.ellipse([(px - size) * SS, (py - size * 1.3) * SS, (px + size) * SS, (py + size * 1.3) * SS],
                         fill=shade(head, r.random_sample() * 1.1 - t * 0.15))
    return _rooted(color)
