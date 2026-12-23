"""Realistic tiles grown from the pixel tiles: one pixel of the 32 px tile becomes an 8x8 patch here
with the same average color, so both packs look alike from afar. Inside the patch, diagonals are
rounded, edges are ragged and bevelled, and every material gets its own fine texture."""
import numpy as np
from PIL import Image

from pack_hd_detail import VARIANTS, detail
from pack_real_kit import noise

SCALE = 8  # texels here for one pixel of the 32 px tile
ALIKE = 26  # colors closer than this (sum over channels) count as one when corners are rounded
# material: texture strength, bevel strength, ragged edge in texels
STYLE = {
    "soil": (0.26, 0.4, 2.4), "stone": (0.17, 0.55, 2.0), "brick": (0.1, 0.55, 0.8),
    "wood": (0.13, 0.35, 0.6), "bark": (0.2, 0.45, 1.6), "rings": (0.1, 0.35, 1.0),
    "grass": (0.34, 0.2, 1.6), "sward": (0.2, 0.2, 0.0), "leaf": (0.36, 0.2, 1.2), "glass": (0.03, 0.12, 0.0),
    "metal": (0.06, 0.4, 0.0), "cloth": (0.08, 0.25, 0.5), "plain": (0.07, 0.45, 1.0),
}
# how far a material's pixel shapes dissolve into each other
SOFT = {"soil": 0.6, "stone": 0.65, "grass": 0.3}


def _rounded(a):
    """Twice the size, with the corners of diagonal staircases filled in. Wraps at the edges."""
    up, down = np.roll(a, 1, 0), np.roll(a, -1, 0)
    left, right = np.roll(a, 1, 1), np.roll(a, -1, 1)

    def alike(p, q):
        return np.abs(p - q).sum(-1) <= ALIKE

    out = np.repeat(np.repeat(a, 2, 0), 2, 1)
    for row, col, side, other, far_side, far_other in (
            (0, 0, left, up, down, right), (0, 1, up, right, left, down),
            (1, 0, down, left, right, up), (1, 1, right, down, up, left)):
        take = alike(side, other) & ~alike(side, far_side) & ~alike(other, far_other)
        out[row::2, col::2][take] = side[take]
    return out


def _moved(a, amount, seed):
    """Reads every texel from a little way off, so that straight pixel edges turn ragged."""
    if not amount:
        return a
    h, w = a.shape[:2]
    y, x = np.mgrid[0:h, 0:w]
    side = max(h, w)
    cells = max(4, side // 14)
    dx, dy = [np.rint((noise(cells, cells, seed + i, side)[:h, :w] - 0.5) * 2 * amount).astype(int) for i in (0, 1)]
    return a[(y + dy) % h, (x + dx) % w]


def _soft(v, reach):
    for axis in (0, 1):
        v = sum(np.roll(v, i, axis) for i in range(-reach, reach + 1)) / (2 * reach + 1)
    return v


def _patches(v, k=SCALE):
    """Sums of `v` over each patch."""
    h, w = v.shape[:2]
    return v.reshape(h // k, k, w // k, k, *v.shape[2:]).sum((1, 3))


def _spread(v, k=SCALE):
    """`v` given per patch, blended between the patch centers. Wraps."""
    for axis in (0, 1):
        n = v.shape[axis]
        at = (np.arange(n * k) + 0.5) / k - 0.5
        low = np.floor(at).astype(int)
        t = (at - low).reshape([-1 if i == axis else 1 for i in range(v.ndim)])
        v = np.take(v, low % n, axis) * (1 - t) + np.take(v, (low + 1) % n, axis) * t
    return v


def _blades(shape, seed):
    """Splits the pixel shapes of a cut-out plant into thin upright blades that sway a little."""
    h, w = shape
    y, x = np.mgrid[0:h, 0:w]
    side = max(h, w)
    sway = (noise(24, 6, seed + 31, side)[:h, :w] - 0.5) * 14
    return (x + np.rint(sway).astype(int)) % 7 < 5


def _matched(rgb, weight, base, seen):
    """Moves colors until every patch that is seen averages the pixel it came from."""
    for round_ in range(14):
        total = np.maximum(_patches(weight), 1e-6)
        off = np.where(seen[..., None], base - _patches(rgb * weight[..., None]) / total[..., None], 0.0)
        # smooth corrections first, so that no patch edges show; the last rounds settle each patch
        rgb = np.clip(rgb + (_spread(off) if round_ < 8 else np.repeat(np.repeat(off, SCALE, 0), SCALE, 1)), 0, 255)
    return rgb


def grow(color, maps, material, seed=0):
    """The realistic color and surface map of one pixel tile and its map."""
    strength, bevel, ragged = STYLE[material]
    base = np.asarray(color.convert("RGBA"), float)
    maps = np.asarray(maps.convert("RGBA"), float)
    h, w = base.shape[0] * SCALE, base.shape[1] * SCALE
    # clear pixels take a mark of their own, so that rounding treats the outline as an edge
    work = base.copy()
    work[..., :3][base[..., 3] < 8] = -400
    for _ in range(3):
        work = _rounded(work)
    work = _moved(work, 0.0 if (base[..., 3] < 8).any() else ragged, seed + 11)
    cut = work[..., 0] < -200
    near = np.repeat(np.repeat(base, SCALE, 0), SCALE, 1)
    rgb = np.where(cut[..., None], near[..., :3], work[..., :3])
    alpha = np.where(cut, 0.0, work[..., 3])
    soften = SOFT.get(material, 0.0)
    if soften:  # loose ground has no real outlines: shade from pixel to pixel instead
        rgb = rgb * (1 - soften) + _moved(_spread(base[..., :3]), ragged * 2, seed + 23) * soften
    lum = rgb @ np.array([0.3, 0.59, 0.11])
    # relief from the drawing itself: light parts stand out, and their upper left edges catch light
    level = _soft(lum, 3)
    spread = max(level.std() * 2.5, 24.0)
    height = np.clip((level - level.mean()) / spread + 0.5, 0, 1)
    slope = np.clip((height - np.roll(height, (3, 3), (0, 1))) * 1.6, -1, 1)
    shade, lift = [np.tile(v, (h // 256, w // 256)) for v in detail(material, seed % VARIANTS)]
    tone = 1 + strength * shade + bevel * slope * 0.22
    rgb = np.clip(_soft(rgb, 1) * tone[..., None], 0, 255)
    rgb = np.clip(rgb + (rgb - _soft(rgb, 2)) * 0.6, 0, 255)  # crisp up what the rounding blurred
    if material == "sward":
        alpha = np.where(_blades(cut.shape, seed), alpha, 0.0)
    weight = (alpha > 7).astype(float)
    seen = base[..., 3] > 7
    rgb = _matched(rgb, weight, base[..., :3], seen & (_patches(weight) > 0))
    out = np.dstack([rgb, alpha]).round().astype(np.uint8)
    surface = _spread(maps)
    # the pixel tile's own relief, smoothed, with only shallow detail on top: deep detail turns spiky
    own = surface[..., 3] / 255
    relief = np.clip(own + (height - 0.5) * 0.07 + (lift - lift.mean()) * 0.07, 0, 1)
    flat = np.repeat(np.repeat(_patches(maps[..., 3:], 1)[..., 0], SCALE, 0), SCALE, 1)
    surface[..., 1:3] = np.repeat(np.repeat(maps[..., 1:3], SCALE, 0), SCALE, 1)  # metal and glow stay exact
    surface[..., 3] = np.where(flat > 0, relief * 254 + 1, 0)
    return Image.fromarray(out, "RGBA"), Image.fromarray(surface.round().astype(np.uint8), "RGBA")


def mismatch(tile, base):
    """How far, in levels of 0 to 255, the tile shrunk to `base` is from it: per pixel, the worst channel.
    Pixels that are clear in the base count only for how much of them the tile covers."""
    small = np.asarray(base.convert("RGBA"), float)
    big = np.asarray(tile.convert("RGBA"), float)
    k = big.shape[0] // small.shape[0]
    weight = (big[..., 3] > 7).astype(float)
    cover = _patches(weight, k) / (k * k)
    mean = _patches(big[..., :3] * weight[..., None], k) / np.maximum(_patches(weight, k), 1)[..., None]
    seen = small[..., 3] > 7
    off = np.where(seen & (cover > 0), np.abs(mean - small[..., :3]).max(-1), 0.0)
    return off, np.abs(cover - seen).mean()
