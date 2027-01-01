"""Writes the modern pack. Supply a second directory only to rebuild the archived look: `python3 -B tools/gen_modern_pack.py [directory [relief]]`.

The modern pack is the realistic one, a layer over the default pack. Its block tiles are grown from the
32 px pixel tiles, one pixel to an 8x8 patch of the same color, with the shape in the material map; tiles
with nothing to add stay the pixel tile itself. The relief pack is a layer over the modern one with
deeper, blockier shapes for bricks, wood, soil and rock. Items are polished pixel icons."""
import json
import re
import shutil
import sys
import zlib
from multiprocessing import Pool
from pathlib import Path

from PIL import Image, ImageEnhance

import pack_hd
import pack_hd_chunky
import texture_art
from pack_hd_materials import material
from pack_palette import save

ROOT = Path(__file__).resolve().parent.parent
DEFAULT = ROOT / "assets/packs/default"
PIXELS = DEFAULT / "sizes/32/textures"
ANIMATED = {"water", "lava"}  # strips with a frame table: the default art stays
# Cracks laid over any block and the skin of creatures keep the default art too.
SHARED = re.compile(r"break_stage_\d+|creature_hurt|creature_\w+_(accent|coat|dark|eye|trim|under)|creature_c_\w+|creature_pack_beast_blanket_\d")


def keeps_default(name):
    return name in ANIMATED or bool(SHARED.fullmatch(name))


def polish(img):
    """A pixel icon, brighter and stronger in color; the shapes stay."""
    rgb = img.convert("RGB").point([round(255 * (v / 255) ** 0.8) for v in range(256)] * 3)
    rgb = ImageEnhance.Color(rgb).enhance(1.12)
    rgb.putalpha(img.getchannel("A"))
    return rgb


def manifest(pack, name, description):
    return {"authors": ["mw-game contributors"], "description": description, "format_version": 1, "id": pack,
            "license": "Project asset, produced by tools/gen_modern_pack.py", "name": name,
            "tile_size": 32 * pack_hd.SCALE, "ui_theme": "modern", "version": "1.0.0"}


def _tile(job):
    """One block tile: grown when it has a material, the pixel tile and its map otherwise."""
    name, out, relief = job
    found = material(name)
    if relief and found not in pack_hd_chunky.SHAPE:
        return
    color = Image.open(PIXELS / "block" / (name + ".png")).convert("RGBA")
    maps = PIXELS / "block" / (name + "_m.png")
    if found is None:
        save(color, out / (name + ".png"))
        if maps.exists():
            save(Image.open(maps).convert("RGBA"), out / (name + "_m.png"))
        return
    flat = Image.new("RGBA", color.size, (25, 0, 0, 255))
    shape = pack_hd_chunky.height if relief else pack_hd.height
    tile, surface = pack_hd.grow(color, Image.open(maps) if maps.exists() else flat, found,
                                 zlib.crc32(name.encode()) % 9973, shape)
    save(tile, out / (name + ".png"))
    save(surface, out / (name + "_m.png"))


def _blocks(out, relief):
    names = sorted(p.stem for p in (PIXELS / "block").glob("*.png")
                   if not p.stem.endswith("_m") and not keeps_default(p.stem))
    target = out / "textures/block"
    shutil.rmtree(target, ignore_errors=True)
    target.mkdir(parents=True)
    with Pool() as pool:
        pool.map(_tile, [(name, target, relief) for name in names], chunksize=16)


def _write_manifest(out, data):
    (out / "pack.json").write_text(json.dumps(data, indent=2, sort_keys=True, ensure_ascii=False) + "\n", encoding="utf-8")


def write(out, relief_out=None):
    out = Path(out)
    _blocks(out, False)
    items = out / "textures/item"
    shutil.rmtree(items, ignore_errors=True)
    for path in sorted((PIXELS / "item").glob("*.png")):
        if not keeps_default(path.stem) and not path.stem.endswith("_m"):
            save(polish(Image.open(path).convert("RGBA")), items / path.name)
    _write_manifest(out, manifest("modern", "Modern", "Pixel colors with fine relief and polished metal."))
    texture_art.overlay(out, "modern")
    if relief_out:
        _blocks(Path(relief_out), True)
        _write_manifest(Path(relief_out), manifest("relief", "Relief", "Blockier, deeper bricks, soil and rock."))
        texture_art.overlay(relief_out, "relief")


def main(args):
    write(*(args or [ROOT / "assets/packs/modern"]))


if __name__ == "__main__":
    main(sys.argv[1:])
