"""Ground of other places and building stone: sand, gravel, snow, brick, marble and the like."""
import numpy as np

from pack_real_ground import _pebbles
from pack_real_kit import N, fbm, flat, image, mix, noise, ramp, rng, shaded, surface, warp


def sand(seed=701):
    """Fine grain over shallow wind ripples."""
    bend = (fbm(4, seed) - 0.5) * 40
    y, x = np.mgrid[0:N, 0:N]
    ripple = 0.5 + 0.5 * np.sin((y + bend + x * 0.25) * 2 * np.pi * 8 / N)
    grain = noise(128, 128, seed + 1)
    drift = fbm(5, seed + 2)
    tone = np.clip(0.5 + (grain - 0.5) * 0.9 + (drift - 0.5) * 0.5 + (ripple - 0.5) * 0.25, 0, 1)
    rgb = ramp(tone, [(182, 160, 112), (208, 188, 138), (224, 206, 158), (240, 226, 184)])
    height = 0.6 + ripple * 0.14 + (grain - 0.5) * 0.18 + (drift - 0.5) * 0.2
    return image(rgb), surface(height, 0.1)


def gravel(seed=711):
    under = fbm(20, seed)
    rgb = ramp(under, [(48, 44, 40), (84, 78, 70)])
    height = 0.15 + under * 0.15
    colors = [(132, 130, 126), (104, 102, 100), (160, 152, 138), (128, 108, 88), (176, 172, 164)]
    rgb, height = _pebbles(rgb, height, seed + 1, 520, 5, 15, colors, 0.45)
    rgb, height = _pebbles(rgb, height, seed + 2, 60, 12, 24, colors, 0.55)
    rgb = rgb * (0.9 + 0.2 * noise(96, 96, seed + 3))[..., None]
    return image(rgb), surface(height, 0.16)


def soft(colors, seed, cells, rough, smooth):
    """An even surface with low swells and grain: snow, clay, terracotta, concrete."""
    swell = fbm(cells, seed, 4)
    grain = noise(128, 128, seed + 1)
    rgb = ramp(np.clip((swell - 0.5) * 1.2 + (grain - 0.5) * rough * 3 + 0.5, 0, 1), colors)
    height = 0.6 + (swell - 0.5) * 0.45 + (grain - 0.5) * rough
    return image(shaded(rgb, height, 0.08)), surface(height, smooth)


def marble(seed=721):
    bend = (fbm(5, seed, 5) - 0.5) * 120
    veins = np.clip(1 - np.abs(warp(fbm(3, seed + 1, 4), bend, bend * 0.4) - 0.5) * 14, 0, 1)
    cloud = fbm(6, seed + 2, 4)
    rgb = ramp(cloud, [(206, 204, 202), (230, 228, 226), (244, 242, 240)])
    rgb = mix(rgb, (140, 142, 150), veins * (0.35 + fbm(8, seed + 3) * 0.6))
    return image(rgb), surface(0.92 + (cloud - 0.5) * 0.05 - veins * 0.03, 0.62)


def bricks(face, mortar, seed=731, rows=4, across=2, smooth=0.12):
    """Courses of fired bricks, every other one moved by half a brick, with worn corners."""
    y, x = np.mgrid[0:N, 0:N].astype(float)
    y = y + (fbm(32, seed) - 0.5) * 4
    x = x + (fbm(32, seed + 1) - 0.5) * 4
    high, wide = N / rows, N / across
    row = np.floor(y / high).astype(int) % rows
    x = x + row * wide / 2
    col = np.floor(x / wide).astype(int) % across
    inx, iny = x % wide, y % high
    edge = np.minimum(np.minimum(inx, wide - inx), np.minimum(iny, high - iny))
    body = np.clip((edge - 4) / 3, 0, 1)
    tone = rng(seed + 2).random_sample((rows, across))[row, col]
    pits = fbm(40, seed + 3, 3)
    rgb = ramp(np.clip(tone * 0.6 + (pits - 0.5) * 1.1 + 0.2, 0, 1), face)
    bed = ramp(noise(96, 96, seed + 4), mortar)
    rgb = bed * (1 - body[..., None]) + rgb * body[..., None]
    height = 0.3 * (1 - body) + (0.78 + (pits - 0.5) * 0.3 + np.clip(edge / 20, 0, 1) * 0.1) * body
    return image(shaded(rgb, height, 0.12)), surface(height, 0.05 + body * smooth)


def layered(seed=741):
    """Sandstone: soft beds of different shades with thin dark partings."""
    y, _ = np.mgrid[0:N, 0:N]
    wave = (fbm(4, seed) - 0.5) * 20
    at = (y + wave) % N
    bed = warp(noise(1, 12, seed + 1), 0 * wave, wave)
    part = np.clip(1 - np.abs(noise(1, 9, seed + 2)[at.astype(int) % N, 0] - 0.5) * 24, 0, 1)
    grain = noise(128, 128, seed + 3)
    rgb = ramp(np.clip((bed - 0.5) * 1.6 + (grain - 0.5) * 0.7 + 0.5, 0, 1),
               [(168, 134, 86), (198, 164, 108), (218, 188, 130), (232, 208, 154)])
    rgb = mix(rgb, (140, 108, 70), part)
    height = 0.6 + (bed - 0.5) * 0.35 + (grain - 0.5) * 0.14 - part * 0.25
    return image(shaded(rgb, height, 0.15)), surface(height, 0.1)


def mossy(rock, seed=751):
    """The bare rock with cushions of moss grown over parts of it."""
    color, maps = (np.asarray(img, float) for img in rock)
    fine = fbm(48, seed, 3)
    cover = np.clip((fbm(5, seed + 1, 4) - 0.5) * 7 + (fine - 0.5) * 2, 0, 1)
    moss = ramp(fine, [(38, 56, 22), (74, 102, 36), (122, 144, 54), (156, 172, 72)])
    rgb = color[..., :3] * (1 - cover[..., None]) + moss * cover[..., None]
    height = maps[..., 3] / 255 * (1 - cover) + (0.8 + (fine - 0.5) * 0.5) * cover
    return image(rgb), surface(height, maps[..., 0] / 255 * (1 - cover) + 0.05 * cover)


def glass(seed=761):
    """A clear pane in a thin metal frame with one faint glint."""
    y, x = np.mgrid[0:N, 0:N].astype(float)
    edge = np.minimum(np.minimum(x, N - 1 - x), np.minimum(y, N - 1 - y))
    frame = edge < 7
    glint = (np.abs(x + y - N * 0.55) < 3) & (x > N * 0.14) & (y > N * 0.14)
    rgb = flat((226, 238, 244))
    metal = ramp(noise(2, 128, seed), [(120, 126, 132), (168, 174, 180)])
    rgb[frame] = metal[frame]
    rgb[(edge < 2) & frame] *= 0.7
    alpha = np.where(frame | glint, 255.0, 0.0)
    return image(rgb, alpha), surface(np.where(edge < 4, 1.0, 0.9), np.where(frame, 0.55, 0.95))
