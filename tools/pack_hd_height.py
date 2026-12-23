"""Height maps grown from the pixel tiles, kept shallow: joints, grooves and dark pixels sit a little
lower behind a narrow slope, so the pixel drawing stays what one sees and the light only picks it out."""
import numpy as np

# material: how deep its lowest pixels sit, how much of that is pixel steps (the rest is joints)
SHAPE = {
    "brick": (0.45, 0.15), "chiseled": (0.35, 0.3), "wood": (0.22, 0.2), "stone": (0.15, 1.0),
    "soil": (0.15, 1.0), "ore": (0.28, 1.0), "grass": (0.1, 1.0), "bark": (0.22, 1.0),
    "rings": (0.15, 1.0), "metal": (0.2, 1.0),
}


def _soft(v, reach):
    for axis in (0, 1):
        v = sum(np.roll(v, i, axis) for i in range(-reach, reach + 1)) / (2 * reach + 1)
    return v


def height(base, material, scale, seed):
    """0 (deepest) to 1 for a tile `scale` times the size of `base` (h, w, rgba)."""
    depth, steps = SHAPE[material]
    lum = base[..., :3] @ np.array([0.3, 0.59, 0.11])
    low, high = np.percentile(lum, (4, 96))
    level = np.clip((lum - low) / max(high - low, 1.0), 0, 1)
    joint = np.zeros(lum.shape, bool)
    if steps < 1:  # the darkest lines of these drawings are their joints and grooves
        middle = np.percentile(lum, 50)
        joint = lum <= middle - (middle - lum.min()) * 0.5
    sunk = np.where(joint, 1.0, (1 - np.rint(level * 2) / 2) * steps)
    top = 1 - depth * np.repeat(np.repeat(sunk, scale, 0), scale, 1)
    return np.clip(_soft(_soft(top, 1), 1), 0, 1)
