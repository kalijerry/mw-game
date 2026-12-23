"""Soil and rock: dirt, bare stone and a path of uneven paving stones with moss between."""
import numpy as np
from PIL import Image

from pack_real_kit import N, cells, fbm, flat, image, mix, noise, ramp, rng, shaded, surface, warp


def _pebbles(rgb, height, seed, count, small, big, colors, lift):
    """Scatters rounded grit over a surface, wrapping at the edges."""
    r = rng(seed)
    y, x = np.mgrid[0:N, 0:N].astype(float)
    x = x + (fbm(32, seed + 1) - 0.5) * 5
    y = y + (fbm(32, seed + 2) - 0.5) * 5
    for _ in range(count):
        cx, cy = r.random_sample(2) * N
        a = small + (big - small) * r.random_sample() ** 3
        b = a * (0.55 + 0.45 * r.random_sample())
        turn = r.random_sample() * np.pi
        dx = (x - cx + N / 2) % N - N / 2
        dy = (y - cy + N / 2) % N - N / 2
        u = dx * np.cos(turn) + dy * np.sin(turn)
        v = dy * np.cos(turn) - dx * np.sin(turn)
        d = (u / a) ** 2 + (v / b) ** 2
        near = d < 2.6
        inside = d < 1
        rgb[near & ~inside] *= 0.86  # the soil shaded around it
        color = np.asarray(colors[r.randint(len(colors))], float) * (0.85 + 0.3 * r.random_sample())
        dome = np.sqrt(np.clip(1 - d, 0, 1))
        rgb[inside] = color * (0.82 + 0.25 * dome[inside])[:, None]
        height[inside] = np.maximum(height[inside], 0.45 + lift * dome[inside] * min(1, a / 7))
    return rgb, height


def soil(seed=101):
    clods = fbm(7, seed, 5, 0.62)
    fine = fbm(48, seed + 3, 3)
    rgb = ramp(np.clip((clods - 0.5) * 1.6 + 0.5 + (fine - 0.5) * 0.9, 0, 1),
               [(86, 62, 43), (130, 96, 66), (164, 126, 86), (194, 157, 112)])
    height = 0.25 + clods * 0.45 + (fine - 0.5) * 0.3
    rgb, height = _pebbles(rgb, height, seed + 5, 420, 1.2, 4, [(150, 120, 90), (92, 70, 52), (170, 150, 124)], 0.35)
    rgb, height = _pebbles(rgb, height, seed + 9, 26, 4, 11, [(156, 138, 116), (128, 114, 98), (178, 158, 128)], 0.5)
    return image(shaded(rgb, height, 0.18)), surface(height, 0.08)


def stone(seed=201):
    bend = (fbm(4, seed) - 0.5) * 50
    strata = warp(fbm(3, seed + 1, 5, 0.6), bend, bend * 0.6)
    grain = fbm(64, seed + 2, 2)
    facet_d, facet_e, facet = cells(4, seed + 3, 1.0)
    tone = rng(seed + 4).random_sample(16)[facet]
    near, far, _ = cells(3, seed + 6, 1.0)  # a few straight-ish fissures along the edges of big blocks
    crack = np.clip(1 - (far - near) / 4, 0, 1) * np.clip((noise(5, 5, seed + 7) - 0.55) * 4, 0, 1)
    height = 0.35 + strata * 0.55 + (tone - 0.5) * 0.14 + (grain - 0.5) * 0.12 - crack * 0.35
    rgb = ramp(np.clip((strata - 0.5) * 1.5 + 0.5 + (tone - 0.5) * 0.3 + (grain - 0.5) * 0.5, 0, 1),
               [(94, 93, 92), (122, 121, 118), (140, 138, 133), (166, 163, 156)])
    rgb = mix(rgb, (128, 112, 90), (fbm(6, seed + 8) - 0.55) * 1.6)  # a warm stain here and there
    rgb = mix(rgb, (70, 69, 68), crack)
    return image(shaded(rgb, height, 0.18)), surface(height, 0.14 + grain * 0.06)


def paving(seed=301):
    """Stones of different sizes with ragged edges; moss and soil in the joints."""
    near, far, owner = cells(4, seed, 0.95)
    r = rng(seed + 1)
    gap = 5 + (fbm(10, seed + 2) - 0.5) * 9
    edge = far - near - gap + (fbm(40, seed + 3) - 0.5) * 6
    stone_mask = np.clip(edge / 2, 0, 1)
    tone = r.random_sample(16)[owner]
    tilt = r.random_sample(16)[owner] - 0.5
    pits = fbm(24, seed + 4, 4, 0.6)
    grain = fbm(72, seed + 5, 2)
    dome = np.clip(edge / 26, 0, 1) ** 0.45
    height = 0.52 + dome * 0.38 + (pits - 0.5) * 0.3 + tilt * 0.12 + (grain - 0.5) * 0.08
    rock = ramp(np.clip(tone * 0.7 + (pits - 0.5) * 1.1 + (grain - 0.5) * 0.6 + 0.2, 0, 1),
                [(104, 97, 86), (138, 129, 114), (163, 153, 135), (186, 176, 155)])
    rock *= (0.8 + 0.2 * np.clip(edge / 9, 0, 1))[..., None]
    moss = fbm(48, seed + 6, 3)
    growth = fbm(5, seed + 7, 4)
    joint = ramp(fbm(40, seed + 8), [(46, 36, 26), (78, 62, 42), (104, 86, 60)])
    joint = mix(joint, ramp(moss, [(40, 58, 24), (78, 104, 38), (128, 148, 56)]), (growth - 0.44) * 6)
    low = 0.12 + moss * 0.3
    creep = np.clip((growth - 0.56) * 5, 0, 1) * np.clip((14 - edge) / 10, 0, 1) * np.clip((moss - 0.42) * 6, 0, 1)
    rgb = joint * (1 - stone_mask[..., None]) + rock * stone_mask[..., None]
    rgb = mix(rgb, ramp(moss, [(56, 74, 28), (96, 122, 44), (140, 160, 62)]), creep)
    height = low * (1 - stone_mask) + height * stone_mask + creep * 0.05
    return image(rgb), surface(height, 0.1 + stone_mask * 0.12)


def ore(speck, plain, rock, seed=331):
    """Nuggets in the bare rock. `speck` and `plain` are the pixel tiles of the ore and of its stone:
    a nugget stays inside the pixels where they differ, rounded off and faceted."""
    color, maps = (np.asarray(img, float) for img in rock)
    grid = np.asarray(speck.convert("RGB"), int), np.asarray(plain.convert("RGB"), int)
    k = N // grid[0].shape[0]
    mask = (np.abs(grid[0] - grid[1]).sum(-1) > 40).repeat(k, 0).repeat(k, 1)
    soft = sum(np.roll(np.roll(mask * 1.0, dy, 0), dx, 1) for dy in range(-8, 9, 4) for dx in range(-8, 9, 4)) / 25
    body = mask & (soft + (fbm(24, seed) - 0.5) * 0.7 > 0.5)
    own = grid[0].repeat(k, 0).repeat(k, 1).astype(float)
    facet = rng(seed + 1).random_sample(64)[cells(8, seed + 2)[2]]
    lit = 0.78 + facet * 0.5 + (fbm(64, seed + 3, 2) - 0.5) * 0.4
    rgb = color[..., :3].copy()
    around = soft > 0.25
    rgb[around & ~body] *= 0.82  # the rock darkens against the nugget
    rgb[body] = np.clip(own * lit[..., None], 0, 255)[body]
    out = maps.copy()
    out[body, 0] = 110 + facet[body] * 90
    out[body, 3] = 205 + facet[body] * 50
    plate = Image.fromarray(np.where(mask[..., None], out, maps).round().astype(np.uint8), "RGBA")
    return image(rgb), plate
