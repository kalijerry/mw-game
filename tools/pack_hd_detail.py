"""The fine texture each material gets inside the patches of `pack_hd`: a shade field of -1 to 1
and a relief field of 0 to 1, both 256 texels square and wrapping."""
import math
from functools import lru_cache

import numpy as np
from PIL import Image, ImageDraw

from pack_real_kit import N, cells, noise, rng

VARIANTS = 4  # different drawings of one material, so that neighbouring blocks differ


def _grain(seed, cx, cy):
    return sum((noise(cx << k, cy << k, seed + k) - 0.5) * g for k, g in ((0, 1.0), (1, 0.6), (2, 0.4)))


def _strokes(seed, count, long, wide, angle, spread):
    """Many small pointed strokes (blades, needles of grain), later ones on top."""
    r = rng(seed)
    shade, height = Image.new("L", (N * 2, N * 2), 108), Image.new("L", (N * 2, N * 2), 40)
    draw, deep = ImageDraw.Draw(shade), ImageDraw.Draw(height)
    for i in range(count):
        x, y = r.random_sample(2) * N
        a = angle + (r.random_sample() - 0.5) * spread
        ln, w = long * (0.6 + 0.8 * r.random_sample()), wide * (0.7 + 0.6 * r.random_sample())
        dx, dy = math.cos(a), math.sin(a)
        up = i / count
        value = int(70 + 130 * (0.4 * up + 0.6 * r.random_sample()))
        for ox in (-N, 0, N):
            for oy in (-N, 0, N):
                px, py = x + ox, y + oy
                if not (-ln < px < N + ln and -ln < py < N + ln):
                    continue
                pts = [(px, py), (px + dx * ln * 0.5 - dy * w, py + dy * ln * 0.5 + dx * w),
                       (px + dx * ln, py + dy * ln), (px + dx * ln * 0.5 + dy * w, py + dy * ln * 0.5 - dx * w)]
                pts = [(u * 2, v * 2) for u, v in pts]
                draw.polygon(pts, fill=value, outline=max(0, value - 70))
                draw.line([pts[0], pts[2]], fill=min(255, value + 45), width=2)
                deep.polygon(pts, fill=int(90 + 160 * up))
    small = [np.asarray(v.resize((N, N), Image.LANCZOS), float) / 255 for v in (shade, height)]
    return (small[0] - small[0].mean()) * 2.2, small[1]


def _fibres(seed, upright):
    """Long grain of boards, or the furrows of bark."""
    bend = (noise(3, 3, seed) - 0.5) * (26 if upright else 14)
    y, x = np.mgrid[0:N, 0:N]
    if upright:
        field = noise(22, 3, seed + 1) * 0.7 + noise(64, 8, seed + 2) * 0.3
        field = field[y, (x + np.rint(bend).astype(int)) % N]
        furrow = np.clip(1 - np.abs(field - 0.5) * 7, 0, 1)
        shade = (field - 0.5) * 1.6 - furrow * 0.8 + _grain(seed + 3, 40, 10) * 0.5
        return shade, np.clip(0.75 - furrow * 0.65 + (field - 0.5) * 0.4, 0, 1)
    field = noise(3, 40, seed + 1) * 0.6 + noise(7, 96, seed + 2) * 0.4
    field = field[(y + np.rint(bend).astype(int)) % N, x]
    line = np.clip(1 - np.abs(field - 0.56) * 11, 0, 1)
    shade = (field - 0.5) * 1.8 - line * 0.6 + _grain(seed + 3, 8, 64) * 0.4
    return shade, np.clip(0.7 + (field - 0.5) * 0.3 - line * 0.2, 0, 1)


def _rings(seed):
    y, x = np.mgrid[0:N, 0:N].astype(float) - (N - 1) / 2
    radius = np.hypot(x, y) + _grain(seed, 6, 6) * 18
    ring = np.sin(radius * 0.55)
    return ring * 0.45 + _grain(seed + 1, 48, 48) * 0.6, 0.65 + ring * 0.12


def _speckle(seed, across, down):
    shade = _grain(seed, across, down) + (noise(128, 128, seed + 5) - 0.5) * 0.6
    return shade, np.clip(0.6 + shade * 0.35, 0, 1)


@lru_cache(64)
def detail(material, variant):
    seed = 9000 + variant * 131
    if material == "soil":  # crumbs of every size lying every way
        shade, height = _strokes(seed, 1500, 9, 4.0, 0.0, 6.3)
        return shade * 0.8 + _grain(seed + 2, 40, 40) * 0.9, height
    if material == "stone":  # one mass of rock: grain, a few broad facets and hairline cracks
        near, far, owner = cells(5, seed, 1.0)
        tilt = rng(seed + 1).random_sample(owner.max() + 1)[owner] - 0.5
        crack = np.clip(1 - (far - near) / 2.5, 0, 1) * np.clip((noise(6, 6, seed + 4) - 0.5) * 5, 0, 1)
        grain = _grain(seed + 2, 20, 28)
        pits = noise(96, 96, seed + 3) - 0.5
        return grain * 1.3 + pits * 0.9 + tilt * 0.4 - crack * 1.2, np.clip(0.65 + grain * 0.4 - crack * 0.5, 0, 1)
    if material in ("grass", "sward"):
        return _strokes(seed, 2600, 11, 1.7, -math.pi / 2, 2.6)
    if material == "leaf":
        return _strokes(seed, 1100, 15, 4.4, math.pi / 2, 3.4)
    if material in ("wood", "bark"):
        return _fibres(seed, material == "bark")
    if material == "rings":
        return _rings(seed)
    if material == "metal":
        return _speckle(seed, 3, 64)
    if material == "cloth":
        return _speckle(seed, 48, 48)
    if material == "glass":
        shade = noise(24, 24, seed)
        y, x = np.mgrid[0:N, 0:N]
        streak = noise(12, 1, seed + 1)[0][(x + y) % N] - 0.5
        return streak * 1.4 + (shade - 0.5) * 0.3, np.full((N, N), 0.6)
    return _speckle(seed, 24, 24)
