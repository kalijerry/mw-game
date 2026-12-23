"""Trees of the biomes above 16 px: birch, pine and steam wood, redwood and the colored leaves.

The colors and seeds are those of `pack_world` and `pack_biomes`; the shapes come from `pack_fine_terrain`."""
from pack_biomes import LEAVES, REDWOOD
from pack_fine_terrain import bark, cut_end, fibres, leaf_tile, noise, tile
from pack_palette import RAMPS, TILE, blend, centered, h
from pack_small_models import SAPLINGS, TRUNK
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
        v = 0.78 + centered(noise(xd, yd, 621, 4), 0.26) + centered(fibres(xd, yd, 622), 0.2)
        return blend(BIRCH, round(min(1, v) * 14) / 14)
    return tile(size, color)


def redwood_bark(size):
    """Thick fibrous ridges that wander, split by deep grooves."""
    def color(xd, yd, x, y):
        across = (xd + noise(xd, yd, 743, 16 / 3) * 2.4) % 4
        v = 0.2 if across < 0.9 else 0.58 if across < 2.3 else 0.74 if across < 3.3 else 0.44
        v += centered(fibres(yd, xd, 744), 0.34)
        return blend(REDWOOD, round(max(0.1, min(1, v)) * 12) / 12)
    return tile(size, color)


def sapling(kind, size):
    """A young tree: a thin forked stem under a crown of the same leaves the grown tree has."""
    dark, light = SAPLINGS[kind]
    colors = [blend([dark, light], t) for t in (0, 0.25, 0.55, 0.8, 1)]
    leaf = leaf_tile(size, colors, 791, 0.1).load()
    tiers = ((2, 2.4), (5, 3.4), (8, 4.4))  # top and half width of each skirt of the pine

    def color(xd, yd, x, y):
        ragged = centered(noise(xd, yd, 793, 1.6), 1.5)
        if kind == "pine":
            inside = any(0 <= yd - top < 4 and abs(xd - 8) + ragged * 0.6 < 0.5 + wide * (yd - top) / 4 for top, wide in tiers)
        else:
            inside = ((xd - 8) / 4.3) ** 2 + ((yd - 6.3) / 3.7) ** 2 + ragged * 0.3 < 1
        if inside:
            return leaf[x, y] if leaf[x, y][3] else colors[0]
        if yd >= 9 and abs(xd - 8 - centered(noise(8, yd, 795, 4), 0.8)) < (1.1 if yd > 14.5 else 0.8):
            return blend([tuple(c * 0.7 for c in TRUNK[:3]), TRUNK[:3]], 0.2 if xd > 8.2 else 1)
        return None
    return tile(size, color)


def tree_tiles(size):
    out = {f"sapling_{k}": sapling(k, size) for k in SAPLINGS}
    out |= {"log_birch_side": birch_bark(size), "log_redwood_side": redwood_bark(size)}
    for i, (name, rind) in enumerate((("birch", BIRCH), ("pine", PINE), ("steam", STEAM), ("redwood", REDWOOD))):
        out[f"log_{name}_top"] = cut_end(size, rind, RAMPS["wood"], 628 + i * 3)
        if name in ("pine", "steam"):
            out[f"log_{name}_side"] = bark(size, rind, 621 + i * 3)
    lifted, lowered = [*GRAY[1:], GRAY[4]], [GRAY[0], *GRAY[:4]]
    for name, colors, seed, gap in (("birch", lifted, 631, 0.36), ("pine", lowered, 641, 0.31), ("steam", GRAY, 651, 0.24)):
        out["leaves_" + name] = leaf_tile(size, colors, seed, gap)
    for i, (name, (colors, gap)) in enumerate(LEAVES.items()):
        out["leaves_" + name] = leaf_tile(size, colors, 751 + i * 3, gap)
    return out
