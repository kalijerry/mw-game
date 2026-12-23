"""Tiles that share a painter and take their color from the pixel pack: other trees, soils,
rocks and the turf of each biome."""
from pathlib import Path

import numpy as np
from PIL import Image

import pack_real_cover as cover
import pack_real_green as green
import pack_real_ground as ground
import pack_real_land as land
import pack_real_wood as wood
from pack_real_kit import fbm, image

TREES = ("pine", "maple", "redwood", "giant", "palm", "citrus", "fruit", "nut", "resin", "frost", "steam")
LEAVES = TREES + ("golden", "rain", "violet")
NEEDLES = ("pine", "redwood", "palm", "frost", "resin")
SWARDS = ("fresh_sward", "lush_sward", "deep_sward", "straw_sward")
TALL = ("tall_fresh_sward", "tall_deep_sward", "tall_straw_sward")
SOILS = ("soil_humus", "soil_bog", "silt", "topsoil_loam")
ROCKS = {"limestone": 811, "basalt": 821, "deep_stone": 831, "cooled_basalt": 841, "bedrock": 851}
EVEN = {"permafrost": (12, 0.16, 0.12), "snow": (6, 0.04, 0.3), "clay": (7, 0.08, 0.12), "terracotta": (8, 0.08, 0.1), "concrete": (10, 0.1, 0.14)}


def _tile(classic, name):
    img = Image.open(classic / (name + ".png")).convert("RGBA")
    return np.asarray(img.crop((0, 0, img.width, img.width)), float)


def mean(classic, name, rows=None):
    """Average color of the opaque texels of a pixel tile, of its top `rows` share if given."""
    a = _tile(classic, name)
    if rows:
        a = a[:max(1, int(a.shape[0] * rows))]
    return a[a[..., 3] > 127][:, :3].mean(0)


def toned(pair, target):
    """The painted tile moved to the average color `target`, keeping its shading."""
    color, maps = pair
    a = np.asarray(color, float)
    own = a[a[..., 3] > 127][:, :3].mean(0)
    return image(a[..., :3] * (target / np.maximum(own, 1)), a[..., 3]), maps


def trees(classic):
    out = {}
    for i, name in enumerate(TREES):
        out[f"log_{name}_side"] = toned(wood.bark(901 + i * 7), mean(classic, f"log_{name}_side"))
        out[f"log_{name}_top"] = toned(wood.cut_end([(52, 38, 28), (100, 76, 54), (140, 112, 82)], 431 + i),
                                       mean(classic, f"log_{name}_top"))
    for i, name in enumerate(LEAVES):
        slim = name in NEEDLES
        long, broad = (30, 0.2) if slim else (23, 0.56)
        color = mean(classic, f"leaves_{name}")
        face = green.leaf_face(1900 if slim else 900, long, 1001 + i * 5, broad=broad)
        clump = green.leaf_face(2200 if slim else 1100, long, 1002 + i * 5, tile=False, side=512, broad=broad)
        out[f"leaves_{name}"] = toned(face, color)
        out[f"leaves_{name}_clump"] = toned(clump, color)
    return out


def earth(classic):
    out = {name: toned(ground.soil(111 + i), mean(classic, name)) for i, name in enumerate(SOILS)}
    out.update({name: toned(ground.stone(seed), mean(classic, name)) for name, seed in ROCKS.items()})
    for name, (cells, rough, smooth) in EVEN.items():
        base = mean(classic, name)
        shades = [np.clip(base * k, 0, 255) for k in (0.86, 1.0, 1.1)]
        out[name] = toned(land.soft(shades, 861 + cells, cells, rough, smooth), base)
    sand = land.sand()
    out["sand"] = toned(sand, mean(classic, "sand"))
    out["red_sand"] = toned(sand, mean(classic, "red_sand"))
    out["sandstone"] = toned(land.layered(), mean(classic, "sandstone"))
    out["gravel"] = land.gravel()
    out["marble"] = land.marble()
    out["brick"] = land.bricks([(122, 58, 44), (160, 82, 58), (184, 104, 74)], [(150, 142, 130), (184, 176, 162)])
    old = land.bricks([(70, 74, 62), (104, 108, 92), (136, 136, 118)], [(40, 44, 34), (62, 70, 48)], 871)
    out["deco_aged_brick"] = toned(old, mean(classic, "deco_aged_brick"))
    out["deco_aged_cobble"] = toned(ground.paving(881), mean(classic, "deco_aged_cobble"))
    out["moss_stone"] = land.mossy(ground.stone(891))
    out["glass"] = land.glass()
    return out


def biomes(classic):
    """Turf of every biome in its own color, and the same turf hanging over dirt at the sides."""
    top, fringe, dirt = green.turf(), green.fringe(), ground.soil()
    out = {}
    for path in sorted(classic.glob("biome_surface_*.png")):
        name = path.stem
        if name.endswith(("_m", "_side")):
            continue
        color = mean(classic, name)
        gray = np.asarray(top[0], float)[..., :3]
        patch = 0.92 + 0.16 * fbm(4, 61)
        rgb = color * (gray / gray.mean((0, 1))) * patch[..., None]
        out[name] = (image(rgb), top[1])
        if not (classic / (name + "_side.png")).exists():
            continue
        hang, hang_maps = toned(fringe, mean(classic, name))
        side = Image.alpha_composite(dirt[0], hang)
        keep = np.asarray(hang)[..., 3:] > 127
        maps = np.where(keep, np.asarray(hang_maps), np.asarray(dirt[1])).astype(np.uint8)
        out[name + "_side"] = (side, Image.fromarray(maps, "RGBA"))
    return out


def plants(classic):
    """Cover sheets of every family, the two-block tufts and the flower spikes."""
    short, high = green.tufts(), cover.tall()
    out = {name: toned(short, mean(classic, name)) for name in SWARDS}
    out.update({name: toned(high, mean(classic, name)) for name in TALL})
    out["tall_sward"] = high
    out["lavender_sward"] = cover.spikes((150, 112, 226))
    out["coral_sward"] = cover.spikes((242, 136, 118), 691)
    return out


def tiles(classic):
    classic = Path(classic)
    out = trees(classic)
    out.update(plants(classic))
    out.update(earth(classic))
    out.update(biomes(classic))
    return out
