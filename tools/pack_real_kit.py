"""Shared pieces of the photo-like painters: tiling noise, tiling cells and map assembly.

Every painter works on `N`x`N` float arrays that wrap at the edges and returns a color
image and its surface map (smoothness, metal, glow, height)."""
import numpy as np
from PIL import Image

N = 256  # texels across one block


def rng(seed):
    return np.random.RandomState(seed)


def noise(cx, cy, seed, n=N):
    """Smooth value noise in 0..1 with `cx` x `cy` cells across the tile."""
    g = rng(seed).random_sample((cy, cx))

    def axis(cells):
        u = np.arange(n) * cells / n
        i = u.astype(int)
        t = u - i
        return i % cells, (i + 1) % cells, t * t * (3 - 2 * t)
    x0, x1, s = axis(cx)
    y0, y1, t = axis(cy)
    top = g[np.ix_(y0, x0)] * (1 - s) + g[np.ix_(y0, x1)] * s
    low = g[np.ix_(y1, x0)] * (1 - s) + g[np.ix_(y1, x1)] * s
    return top * (1 - t[:, None]) + low * t[:, None]


def fbm(cells, seed, octaves=4, gain=0.55, n=N):
    total, weight, amp = 0, 0, 1.0
    for k in range(octaves):
        total = total + noise(cells << k, cells << k, seed + 17 * k, n) * amp
        weight += amp
        amp *= gain
    return total / weight


def warp(field, dx, dy):
    """`field` read at positions moved by `dx`, `dy` texels."""
    y, x = np.mgrid[0:N, 0:N]
    return field[(y + np.rint(dy).astype(int)) % N, (x + np.rint(dx).astype(int)) % N]


def cells(count, seed, jitter=0.9):
    """Tiling cells on a jittered `count` x `count` grid: distance to the nearest and the next
    point in texels, and the number of the nearest cell. Edges are bent by noise."""
    r, step = rng(seed), N / count
    gy, gx = np.mgrid[0:count, 0:count]
    px = ((gx + 0.5 + (r.random_sample(gx.shape) - 0.5) * jitter + 0.5 * (gy % 2)) * step).ravel()
    py = ((gy + 0.5 + (r.random_sample(gy.shape) - 0.5) * jitter) * step).ravel()
    y, x = np.mgrid[0:N, 0:N].astype(float)
    x = x + (fbm(8, seed + 1) - 0.5) * step * 0.45
    y = y + (fbm(8, seed + 2) - 0.5) * step * 0.45
    first = np.full((N, N), 1e9)
    second = np.full((N, N), 1e9)
    owner = np.zeros((N, N), int)
    for i in range(len(px)):
        dx = (x - px[i] + N / 2) % N - N / 2
        dy = (y - py[i] + N / 2) % N - N / 2
        d = np.hypot(dx, dy)
        near = d < first
        second = np.where(near, first, np.minimum(second, d))
        owner = np.where(near, i, owner)
        first = np.where(near, d, first)
    return first, second, owner


def mix(a, b, t):
    t = np.clip(t, 0, 1)[..., None]
    return a * (1 - t) + np.asarray(b, float) * t


def flat(color, shape=(N, N)):
    return np.zeros(shape + (3,)) + np.asarray(color, float)


def ramp(t, colors):
    """Color along a list of stops, `t` in 0..1."""
    stops = np.linspace(0, 1, len(colors))
    c = np.asarray(colors, float)
    return np.stack([np.interp(t, stops, c[:, k]) for k in range(3)], -1)


def image(rgb, alpha=None):
    a = np.full(rgb.shape[:2], 255.0) if alpha is None else alpha
    return Image.fromarray(np.dstack([np.clip(rgb, 0, 255), a]).round().astype(np.uint8), "RGBA")


def surface(height, smooth):
    """Surface map: `height` 0..1 with 1 at the block face, `smooth` 0..1."""
    h = np.clip(height, 0, 1) * 254 + 1
    s = np.clip(np.zeros_like(h) + smooth, 0, 1) * 255
    zero = np.zeros_like(h)
    return Image.fromarray(np.dstack([s, zero, zero, h]).round().astype(np.uint8), "RGBA")


def shaded(rgb, height, strength):
    """Darkens what lies low, as dirt settles in hollows."""
    return rgb * (1 - strength * (1 - np.clip(height, 0, 1)))[..., None]
