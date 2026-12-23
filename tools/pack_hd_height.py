"""Height maps grown from the pixel tiles: bricks stand proud of deep joints with rounded edges, and
every pixel sits on its own small step, so a low sun picks the drawing out in relief."""
import numpy as np

from pack_real_kit import cells, noise, rng

# material: depth of the pixel steps, width of the sloped edge in texels, lumps to a side of the tile
SHAPE = {
    "brick": (0.12, 20, 0), "chiseled": (0.08, 14, 0), "wood": (0.08, 8, 0),
    "stone": (0.14, 18, 4), "soil": (0.18, 12, 6), "ore": (0.14, 18, 4),
    "grass": (0.3, 10, 7), "bark": (0.3, 12, 4), "rings": (0.12, 0, 0),
}
STEPS = 4  # how many levels the pixels of a tile are sorted into


def _lumps(shape, count, scale, seed):
    """Stones or clods with stepped outlines: which one each texel is in, and a height for each."""
    side = max(shape)
    owner = cells(count, seed, 0.9)[2][::scale, ::scale]  # one value to a pixel of the tile
    owner = np.tile(owner, (side // 256 * 1, side // 256 * 1))[:shape[0] // scale, :shape[1] // scale]
    owner = np.repeat(np.repeat(owner, scale, 0), scale, 1)
    heights = 0.45 + 0.55 * rng(seed + 1).random_sample(count * count)
    return owner, heights[owner]


def _soft(v, reach):
    for axis in (0, 1):
        v = sum(np.roll(v, i, axis) for i in range(-reach, reach + 1)) / (2 * reach + 1)
    return v


def _away(body, most):
    """How many texels each texel of `body` is from the nearest one outside it, up to `most`. Wraps."""
    out = np.where(body, most, 0)
    for step in range(1, most):
        near = np.zeros_like(body)
        for axis in (0, 1):
            for shift in (1, -1):
                near |= np.roll(out, shift, axis) == step - 1
        out[near & (out == most)] = step
    return out


def height(base, material, scale, seed):
    """0 (deepest) to 1 for a tile `scale` times the size of `base` (h, w, rgba). Bricks and stones
    stand out as whole blocks with wide sloped sides, so that the light shades one side of each."""
    steps, edge, count = SHAPE[material]
    lum = base[..., :3] @ np.array([0.3, 0.59, 0.11])
    low, high = np.percentile(lum, (4, 96))
    level = np.clip((lum - low) / max(high - low, 1.0), 0, 1)

    def grown(v):
        return np.repeat(np.repeat(v, scale, 0), scale, 1)

    body = np.ones((lum.shape[0] * scale, lum.shape[1] * scale), bool)
    block = np.ones(body.shape)
    if count:
        owner, block = _lumps(body.shape, count, scale, seed + 41)
        body = (owner == np.roll(owner, -2, 0)) & (owner == np.roll(owner, -2, 1))
    elif edge:  # the darkest lines of these drawings are their joints and grooves
        middle = np.percentile(lum, 50)
        solid = lum > middle - (middle - lum.min()) * 0.5
        inside = level[solid]
        level = np.clip((level - inside.min()) / max(np.ptp(inside), 1e-6), 0, 1)
        body = grown(solid)
    level = grown(np.rint(level * (STEPS - 1)) / (STEPS - 1))
    top = block * (1 - steps) + level * steps
    if edge:
        rise = _away(body, edge + 1) / edge
        top = top * np.clip(rise, 0, 1)  # a straight slope: it catches the light as one face
    return np.clip(_soft(_soft(top, 1), 1), 0, 1)
