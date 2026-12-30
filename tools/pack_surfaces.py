"""Writes the surface maps `<tile>_m.png` of a pack, and finds the blocks whose tiles glow.

Runs after the color tiles are on disk and only reads those, so it depends on no painter."""
from functools import lru_cache
from pathlib import Path

from PIL import Image

import art_painted
import pack_handdrawn

from pack_palette import save
import texture_art
from pack_surface_rules import _raised as raised, ruled, surface_of
from pack_tech_blocks import surface_looks

DARK_METAL = 95  # mean brightest channel under which hand-drawn metal would read as black
SCREEN = 0.35  # glow strength of signs, screens and lamp fields on blocks that do not light the world; the others use 1


def _painted_if_dark(found, art):
    """原稿里暗得快成黑色的钢面按涂漆钢处理：金属只反射自身颜色，暗底色当金属画出来就是一块黑。"""
    color, metal = art.convert("RGB").tobytes(), found.getchannel("G").tobytes()
    bare = [max(color[i * 3:i * 3 + 3]) for i, m in enumerate(metal) if m]
    if bare and sum(bare) / len(bare) <= DARK_METAL:
        r, _, b, a = found.split()
        return Image.merge("RGBA", (r, Image.new("L", found.size), b, a))
    return found


def maps(tiles, blocks, classic_dir=None, painted=lambda name: True, hand_art=False, script=None):
    """Name -> surface map of every color tile in the directory `tiles`. A pack with its own art passes the 16 px
    tiles as `classic_dir` and says with `painted` which tiles it painted itself; `hand_art` says that it shows the hand-drawn machines."""
    # `script` 是没套美术改动的方块表：美术换掉某个方块的贴图后，脚本贴图照样认得自己的材质。
    looks, source = {**surface_looks(script or {}), **surface_looks(blocks)}, Path(classic_dir or tiles)

    @lru_cache(None)
    def classic(name):
        return Image.open(source / (name + ".png")).convert("RGBA")

    @lru_cache(None)
    def own(name):
        return Image.open(Path(tiles) / (name + ".png")).convert("RGBA")

    out = {}
    # 美术新起名字的贴图没有脚本材质规则：不猜，材质图用美术自己画的（没画就没有）。
    drawn_new = art_painted.names() | {key.rsplit("/", 1)[1] for pack in texture_art.PACKS
                                       for key in texture_art.sources(pack) if "block/" in key}
    for path in sorted(Path(tiles).glob("*.png")):
        if not path.stem.endswith("_m"):
            hand = path.stem in pack_handdrawn.NAMES
            new = path.stem in pack_handdrawn.NEW  # 没有脚本版可照着定材质，各尺寸都放大原稿的材质图；`hand_art` 的包画的就是原稿。
            if hand and (new or hand_art or not classic_dir and own(path.stem).size == (16, 16)):
                drawn_map = pack_handdrawn.surface(path.stem).resize(own(path.stem).size, Image.NEAREST)
                out[path.stem] = raised(_painted_if_dark(drawn_map, own(path.stem)))
                continue
            # 别的材质包画的是脚本版样子，和手绘原稿对不上，仍照脚本版定材质。
            drawn = pack_handdrawn.scripted if hand and classic_dir else classic
            if path.stem in drawn_new and not ruled(path.stem, looks):
                continue
            found = surface_of(path.stem, own(path.stem), drawn, own, painted(path.stem), looks)
            if found:
                out[path.stem] = found
    return out


def write_maps(tiles, found):
    for old in Path(tiles).glob("*_m.png"):
        old.unlink()
    for name, img in found.items():
        save(img, Path(tiles) / (name + "_m.png"))


def _textures(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, (dict, list)):
        for part in value.values() if isinstance(value, dict) else value:
            yield from _textures(part)


def with_emission(blocks, found):
    """`blocks` with `emission` on those that show something glowing but do not light the world."""
    glowing = {name for name, img in found.items() if img.getchannel("B").getextrema()[1] > 0}
    drawn = ("faces", "parts", "texture", "core", "arm", "bushy")
    return {key: {**spec, "emission": SCREEN} if "light" not in spec and glowing & set(_textures([spec.get(k) for k in drawn])) else spec
            for key, spec in blocks.items()}
