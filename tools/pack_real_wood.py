"""Bark, cut ends and boards."""
import numpy as np

from pack_real_kit import N, cells, fbm, flat, image, mix, noise, ramp, rng, shaded, surface, warp


def bark(seed=401):
    """Deep, unbroken upright furrows with flaky plates between them."""
    sway = (noise(3, 4, seed) - 0.5) * 34 + (noise(8, 10, seed + 1) - 0.5) * 12
    base = noise(11, 2, seed + 2) * 0.75 + noise(23, 3, seed + 3) * 0.25
    ridge = warp(base, sway, 0 * sway)
    furrow = np.clip(1 - np.abs(ridge - 0.5) * 7.5, 0, 1)
    flake = warp(noise(20, 7, seed + 4), sway, 0 * sway)
    grain = noise(96, 20, seed + 5)
    across = np.clip(1 - np.abs(noise(6, 14, seed + 6) - 0.5) * 16, 0, 1) * (1 - furrow)
    height = 0.82 - furrow ** 0.8 * 0.72 + (flake - 0.5) * 0.28 + (grain - 0.5) * 0.14 - across * 0.18
    rgb = ramp(np.clip((flake - 0.5) * 1.3 + (grain - 0.5) * 0.9 + 0.55, 0, 1),
               [(70, 52, 38), (108, 82, 58), (138, 108, 78), (170, 140, 104)])
    rgb = mix(rgb, (44, 31, 22), furrow ** 0.7)
    rgb = mix(rgb, (58, 43, 31), across * 0.8)
    return image(shaded(rgb, height, 0.2)), surface(height, 0.07)


def birch(seed=451):
    """Pale paper bark with dark broken dashes and a few knots."""
    r = rng(seed)
    y, x = np.mgrid[0:N, 0:N].astype(float)
    x = x + (fbm(14, seed + 1, 4) - 0.5) * 22
    y = y + (fbm(20, seed + 2, 4) - 0.5) * 12
    tone = fbm(5, seed + 3, 4)
    paper = noise(8, 64, seed + 4)
    rgb = ramp(np.clip((tone - 0.5) * 1.4 + (paper - 0.5) * 0.6 + 0.55, 0, 1),
               [(176, 176, 172), (206, 206, 200), (226, 226, 220), (240, 239, 232)])
    height = 0.72 + (paper - 0.5) * 0.14 + (tone - 0.5) * 0.2
    marks = [(2.2, 9, 34)] * 46 + [(6, 26, 46)] * 9 + [(13, 18, 30)] * 3
    for tall, short, long in marks:
        cx, cy = r.random_sample(2) * N
        a = short + r.random_sample() * (long - short)
        b = tall * (0.6 + 0.8 * r.random_sample())
        dx = (x - cx + N / 2) % N - N / 2
        dy = (y - cy + N / 2) % N - N / 2
        d = (dx / a) ** 2 + (dy / b) ** 2 + np.abs(dx / a) * 0.3
        mark = np.clip((1.1 - d) * 3, 0, 1) * np.clip(noise(48, 40, seed + 5) * 2.2 - 0.25, 0, 1)
        rgb = mix(rgb, (46, 43, 40), mark)
        height = height - mark * (0.3 if tall > 3 else 0.16)
    return image(shaded(rgb, height, 0.15)), surface(height, 0.18)


def cut_end(rim, seed=421):
    """Growth rings inside a band of bark, split by a few cracks."""
    y, x = np.mgrid[0:N, 0:N].astype(float) - (N - 1) / 2
    wob = (fbm(6, seed) - 0.5) * 16
    radius = np.hypot(x, y) + wob
    square = np.maximum(np.abs(x), np.abs(y)) + wob * 0.4
    ring = 0.5 + 0.5 * np.sin(radius * 0.42 + fbm(12, seed + 1) * 4)
    grain = fbm(64, seed + 2, 2)
    rgb = ramp(np.clip(ring * 0.6 + grain * 0.4, 0, 1), [(140, 104, 66), (176, 140, 94), (202, 170, 120)])
    height = 0.7 + ring * 0.08 + (grain - 0.5) * 0.08
    angle = np.arctan2(y, x)
    split = np.clip(1 - np.abs(noise(7, 7, seed + 3) - 0.5) * 3, 0, 1) * np.clip(np.cos(angle * 5 + radius * 0.02) - 0.97, 0, 1) * 33
    rgb = mix(rgb, (70, 48, 30), split)
    height = height - split * 0.35
    outer = np.clip((square - 108) / 6, 0, 1)
    rough = fbm(30, seed + 4, 3)
    rgb = rgb * (1 - outer[..., None]) + ramp(rough, rim) * outer[..., None]
    height = height * (1 - outer) + (0.6 + rough * 0.4) * outer
    return image(rgb), surface(height, 0.1)


def planks(seed=501):
    y, x = np.mgrid[0:N, 0:N]
    board = y // 64
    r = rng(seed)
    shift = (r.random_sample(4) * N).astype(int)[board]
    tone = r.random_sample(4)[board]
    grain = warp(noise(5, 56, seed + 1), shift, (fbm(5, seed + 2) - 0.5) * 14)
    fine = noise(24, 128, seed + 3)
    end = (x + shift) % N
    seam = np.clip(np.minimum(y % 64, 63 - y % 64) / 3, 0, 1) * np.clip(np.minimum(end, N - 1 - end) / 3, 0, 1)
    rgb = ramp(np.clip((grain - 0.5) * 1.6 + 0.5 + (fine - 0.5) * 0.5 + (tone - 0.5) * 0.35, 0, 1),
               [(160, 120, 78), (190, 148, 100), (212, 172, 120), (228, 192, 142)])
    rgb = mix(rgb, (60, 42, 28), 1 - seam)
    height = (0.72 + (grain - 0.5) * 0.18 + (fine - 0.5) * 0.1) * (0.45 + 0.55 * seam)
    return image(rgb), surface(height, 0.22 + fine * 0.08)
