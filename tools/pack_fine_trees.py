"""Trees of the biomes above 16 px: birch, pine and steam wood, redwood and the colored leaves.

The colors and seeds are those of `pack_world` and `pack_biomes`; the shapes come from `pack_fine_terrain`."""
import math

from pack_biomes import LEAVES, REDWOOD
from pack_fine_terrain import bark, cut_end, leaf_tile, noise, tile
from pack_palette import RAMPS, TILE, blend, centered, h
from pack_world import BIRCH, PINE, STEAM

SCARS = ((3.0, 2.4, 2.6), (11.5, 5.3, 3.2), (6.5, 8.6, 2.0), (14.6, 11.2, 2.4), (2.6, 13.4, 3.0), (9.4, 14.3, 1.5))  # x, y, half width
GRAY = RAMPS["gray_tint"]


def birch_bark(size):
    """Pale papery bark: dark lens-shaped scars with a torn edge, thin dashes between them."""
    def color(xd, yd, x, y):
        for sx, sy, wide in SCARS:
            dx = ((xd - sx + 8) % TILE - 8) / wide
            dy = (yd - sy + 8) % TILE - 8 + centered(noise(xd, yd, 629, 1), 0.7)
            thick = 0.85 * (1 - dx * dx)
            if abs(dy) < thick:
                return BIRCH[0] if abs(dy) < thick * 0.6 or dy < 0 else BIRCH[1]
        if h(x * TILE // size // 2, y, 627) > 0.965:
            return BIRCH[2]
        v = 0.78 + centered(noise(xd, yd, 621, 4), 0.26) + centered(noise(xd / 4, yd, 622, 0.5), 0.2)
        return blend(BIRCH, round(min(1, v) * 14) / 14)
    return tile(size, color)


def redwood_bark(size):
    """Thick fibrous ridges that wander, split by deep grooves."""
    def color(xd, yd, x, y):
        across = (xd + noise(xd, yd, 743, 16 / 3) * 2.4) % 4
        v = 0.34 + 0.5 * math.sin(min(1, across / 3.4) * math.pi) ** 0.7 - (0.12 if across > 3.4 else 0)
        v += centered(noise(yd / 4, xd, 744, 0.5), 0.3) - (0.1 if across > 2 else 0)
        return blend(REDWOOD, round(max(0.1, min(1, v)) * 12) / 12)
    return tile(size, color)


def tree_tiles(size):
    out = {"log_birch_side": birch_bark(size), "log_redwood_side": redwood_bark(size)}
    for i, (name, rind) in enumerate((("birch", BIRCH), ("pine", PINE), ("steam", STEAM), ("redwood", REDWOOD))):
        out[f"log_{name}_top"] = cut_end(size, rind, RAMPS["wood"], 628 + i * 3)
        if name in ("pine", "steam"):
            out[f"log_{name}_side"] = bark(size, rind, 621 + i * 3)
    lifted, lowered = [*GRAY[1:], GRAY[4]], [GRAY[0], *GRAY[:4]]
    for name, colors, seed, gap in (("birch", lifted, 631, 0.28), ("pine", lowered, 641, 0.2), ("steam", GRAY, 651, 0.24)):
        out["leaves_" + name] = leaf_tile(size, colors, seed, gap)
    for i, (name, (colors, gap)) in enumerate(LEAVES.items()):
        out["leaves_" + name] = leaf_tile(size, colors, 751 + i * 3, gap + 0.04)
    return out
