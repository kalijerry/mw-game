"""Which blocks of the default pack stand in the world as a machine rig.

What a topic file may say is in `pack_rig_topics`."""
import io

from PIL import Image

import rig_art
from gen_rigs import dump
from pack_rig_tiles import tiles
from pack_rig_topics import topics, write_topics


def merged(field):
    """One table out of the topics' own; a key that two topics claim is an error."""
    out = {}
    for topic, module in topics().items():
        for key, value in getattr(module, field, {}).items():
            if key in out:
                raise ValueError(f"{topic}: {field} already has {key}")
            out[key] = value
    return out


BLOCK_RIGS = merged("BLOCKS")


def _shapes():
    """The shipped rigs, topic by topic."""
    out = {}
    for topic, module in topics().items():
        names = {*getattr(module, "BLOCKS", {}).values(), *getattr(module, "LOOSE", ())}
        if names:
            out[topic] = {name: module.RIGS[name]() for name in sorted(names)}
    return out


def rig_block_tiles(size=16):
    """The tiles the shipped rigs use; hand-painted sheets come already at `size`."""
    solids = [
        s
        for shapes in _shapes().values()
        for rig in shapes.values()
        for group_list in (rig["groups"], rig.get("lod_mid", ()), rig.get("lod_far", ()))
        for g in group_list
        for s in g["solids"]
    ]
    used = {t for s in solids for t in [*s["tex"].values(), *(f["t"] for f in s.get("skin", ()))]}
    out = {name: image for name, image in tiles(size).items() if name in used}
    drawn = rig_art.tiles()
    painted = rig_art.sheet_tiles(size)
    for name in sorted(used - set(tiles(size)) - set(painted)):  # 脚本里没有的材质，用工程文件自带的那张
        if name not in drawn:
            raise ValueError(f"造型用了不存在的材质 {name}")
        image = Image.open(io.BytesIO(drawn[name])).convert("RGBA")
        if image.size != (16, 16):
            raise ValueError(f"新材质 {name} 要 16×16，现在是 {image.size}")
        out[name] = image
    out.update((name, image) for name, image in painted.items() if name in used)
    return out


def with_rigs(table):
    """The block table with the rig of each machine that has one."""
    return {name: {**entry, "rig": BLOCK_RIGS[name.removeprefix("base:")]} if name.removeprefix("base:") in BLOCK_RIGS else entry
            for name, entry in table.items()}


def write_rigs(out):
    write_topics(out / "models" / "rigs", ".json", {topic: dump(shapes) for topic, shapes in _shapes().items()})
