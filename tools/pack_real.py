"""The photo-like tiles of the modern pack, 256 texels a block; `gen_modern_pack.py` writes them."""
from pathlib import Path

from PIL import Image

import pack_real_green as green
import pack_real_ground as ground
import pack_real_variants as variants
import pack_real_wood as wood
from pack_palette import save

SIZE = 256  # the width of a block tile here, and so the pack's `tile_size`
BARK = [(52, 38, 28), (100, 76, 54), (140, 112, 82)]
PALE = [(96, 94, 90), (196, 196, 190), (232, 232, 226)]


def tiles():
    return {
        "dirt": ground.soil(),
        "stone": ground.stone(),
        "deco_stone_brick": ground.paving(),
        "log_side": wood.bark(),
        "log_top": wood.cut_end(BARK),
        "log_birch_side": wood.birch(),
        "log_birch_top": wood.cut_end(PALE, 431),
        "planks": wood.planks(),
        "grass_top": green.turf(),
        "grass_side_overlay": green.fringe(),
        "meadow_sward": green.tufts(),
        "leaves": green.leaf_face(900, 24, 701),
        "leaves_clump": green.leaf_face(1100, 26, 702, tile=False, side=512),
        "leaves_birch": green.leaf_face(1300, 19, 703, lift=16),
        "leaves_birch_clump": green.leaf_face(1500, 21, 704, lift=16, tile=False, side=512),
    }


def ores(classic, rock):
    """Every ore of the pixel pack in the directory `classic`, set into the bare stone here."""
    def tile(name):
        return Image.open(classic / (name + ".png")).convert("RGBA")
    names = sorted(p.stem for p in classic.glob("ore_*.png") if not p.stem.endswith("_m") and not p.stem.startswith("ore_root"))
    return {name: ground.ore(tile(name), tile("stone"), rock) for name in names}


def write(out, classic):
    root = Path(out) / "textures/block"
    root.mkdir(parents=True, exist_ok=True)
    found = tiles()
    found.update(variants.tiles(classic))
    found.update(ores(Path(classic), found["stone"]))
    for name, (color, surface) in found.items():
        save(color, root / (name + ".png"))
        save(surface, root / (name + "_m.png"))

