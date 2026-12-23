"""Realistic tiles grown from the pixel tiles: one pixel of the 32 px tile becomes an 8x8 patch here
with the same average color, so both packs look alike from afar. Colors stay the pixel
drawing with a fine grain; the shape comes from the height map, which the renderer lights."""
import numpy as np
from PIL import Image

from pack_hd_detail import VARIANTS, detail
from pack_hd_height import SHAPE, height
from pack_hd_sward import blades

SCALE = 8  # texels here for one pixel of the 32 px tile
ALIKE = 26  # colors closer than this (sum over channels) count as one when corners are rounded
# material: strength of the fine grain painted into the colors, which carry no light or shadow
STYLE = {
    "soil": 0.04, "stone": 0.03, "ore": 0.03, "brick": 0.03, "chiseled": 0.02, "wood": 0.04, "bark": 0.07,
    "rings": 0.03, "grass": 0.08, "sward": 0.2, "leaf": 0.3, "glass": 0.02, "metal": 0.01, "cloth": 0.04,
    "plain": 0.03,
}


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


def _matched(rgb, weight, base, seen, smooth):
    """Moves colors until every patch that is seen averages the pixel it came from."""
    for round_ in range(smooth + 3 if smooth else 3):
        total = np.maximum(_patches(weight), 1e-6)
        off = np.where(seen[..., None], base - _patches(rgb * weight[..., None]) / total[..., None], 0.0)
        # smooth corrections first, so that no patch edges show; the last rounds settle each patch
        rgb = np.clip(rgb + (_spread(off) if round_ < smooth else np.repeat(np.repeat(off, SCALE, 0), SCALE, 1)), 0, 255)
    return rgb


def grow(color, maps, material, seed=0, shape=height):
    """The realistic color and surface map of one pixel tile and its map."""
    strength = STYLE[material]
    base = np.asarray(color.convert("RGBA"), float)
    maps = np.asarray(maps.convert("RGBA"), float)
    h, w = base.shape[0] * SCALE, base.shape[1] * SCALE
    near = np.repeat(np.repeat(base, SCALE, 0), SCALE, 1)
    shade, lift = [np.tile(v, (h // 256, w // 256)) for v in detail(material, seed % VARIANTS)]
    cutout = (base[..., 3] < 8).any()
    leaves = 1.0
    if material == "sward":  # cards are drawn blade by blade
        rgb, alpha, leaves = blades(base, SCALE, seed)
    elif cutout:  # leaf outlines have their diagonals rounded
        work = base.copy()
        work[..., :3][base[..., 3] < 8] = -400
        for _ in range(3):
            work = _rounded(work)
        cut = work[..., 0] < -200
        rgb = np.where(cut[..., None], near[..., :3], work[..., :3])
        alpha = np.where(cut, 0.0, work[..., 3])
    else:  # solid blocks keep the pixel drawing as it is; the relief and the light do the shaping
        rgb, alpha = near[..., :3].copy(), near[..., 3]
    rgb = np.clip(rgb * ((1 + strength * shade) * leaves)[..., None], 0, 255)
    weight = (alpha > 7).astype(float)
    seen = base[..., 3] > 7
    rgb = _matched(rgb, weight, base[..., :3], seen & (_patches(weight) > 0), 8 if cutout else 0)
    out = np.dstack([rgb, alpha]).round().astype(np.uint8)
    surface = _spread(maps)
    if cutout or material not in SHAPE:  # cards, leaves and glassy things keep the pixel tile's own relief with a little grain
        relief = np.clip(surface[..., 3] / 255 + (lift - lift.mean()) * 0.07, 0, 1)
    else:
        relief = np.clip(shape(base, material, SCALE, seed) + (lift - lift.mean()) * 0.015, 0, 1)
    if material == "metal":  # polished: it mirrors the sun and the sky
        surface[..., 0] = np.maximum(surface[..., 0], 205)
    surface[..., 1:3] = np.repeat(np.repeat(maps[..., 1:3], SCALE, 0), SCALE, 1)  # metal and glow stay exact
    if material == "metal":
        surface[..., 1] = 0  # a full metal shows only what it mirrors, which turns the block dark
    surface[..., 3] = np.where(np.repeat(np.repeat(maps[..., 3], SCALE, 0), SCALE, 1) > 0, relief * 254 + 1, 0)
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
