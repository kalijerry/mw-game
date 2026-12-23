"""Height maps grown from the pixel tiles: bricks stand proud of deep joints with rounded edges, and
every pixel sits on its own small step, so a low sun picks the drawing out in relief."""
import numpy as np

from pack_real_kit import noise

# material: depth of the pixel steps, depth of the broad lumps, width of a brick's rounded edge in texels
SHAPE = {
    "brick": (0.16, 0.06, 11), "chiseled": (0.1, 0.0, 9), "wood": (0.1, 0.05, 5),
    "stone": (0.4, 0.28, 0), "soil": (0.45, 0.3, 0), "ore": (0.4, 0.28, 0),
    "grass": (0.5, 0.3, 0), "bark": (0.5, 0.25, 0), "rings": (0.15, 0.0, 0),
}
STEPS = 5  # how many levels the pixels of a tile are sorted into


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
    """0 (deepest) to 1 for a tile `scale` times the size of `base` (h, w, rgba)."""
    steps, lumps, edge = SHAPE[material]
    lum = base[..., :3] @ np.array([0.3, 0.59, 0.11])
    low, high = np.percentile(lum, (4, 96))
    level = np.clip((lum - low) / max(high - low, 1.0), 0, 1)
    body = np.ones(level.shape, bool)
    if edge:  # the darkest lines of these drawings are their joints and grooves
        body = lum > np.percentile(lum, 50) - (np.percentile(lum, 50) - lum.min()) * 0.5
        inside = level[body]
        level = np.clip((level - inside.min()) / max(np.ptp(inside), 1e-6), 0, 1)
    level = np.rint(level * (STEPS - 1)) / (STEPS - 1)

    def grown(v):
        return np.repeat(np.repeat(v, scale, 0), scale, 1)

    top = grown(level) * steps
    side = max(top.shape)
    if lumps:
        top = top + noise(6, 6, seed + 41, side)[:top.shape[0], :top.shape[1]] * lumps
    top = top + 1 - steps - lumps
    if edge:
        rise = _away(grown(body), edge + 1) / edge
        top = top * np.sqrt(np.clip(rise * (2 - rise), 0, 1))  # a rounded shoulder
    return np.clip(_soft(_soft(top, 1), 1), 0, 1)
