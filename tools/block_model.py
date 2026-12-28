#!/usr/bin/env python3
"""方块和建模软件工程文件互转（要 Pillow）。

    python3 -B tools/block_model.py export <方块名>…   # 写到 art/blocks/
    python3 -B tools/block_model.py check             # art/blocks/ 能不能进游戏，画过哪些贴图

改完跑 `gen_default_pack.py`。约定见 `art/README.md`。"""
import base64
import json
import sys
import uuid
from pathlib import Path

from PIL import Image

import block_art
from pack_tables import read_blocks

PACK = Path(__file__).resolve().parent.parent / "assets/packs/default"


def source(name):
    """默认档（16 像素）的这张贴图。"""
    path = PACK / "textures/block" / f"{name}.png"
    if path.exists():
        return path
    raise block_art.BlockError(f"默认包里没有贴图 {name}")


def finer(name):
    """32、64 档里不是简单放大默认档的那几张：它们有自己的画法，一起放进工程文件。"""
    for size in block_art.FINER:
        path = PACK / f"sizes/{size}/textures/block/{name}.png"
        if path.exists():
            with Image.open(path) as own, Image.open(source(name)) as base:
                if block_art.mark(own.convert("RGBA")) != block_art.mark(block_art.scaled(name, base.convert("RGBA"), size)):
                    yield f"{name}@{size}", path


def uvs(lo, hi):
    """按位置取 UV：在软件里直接往面上画，位置和游戏里一致。"""
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    return {"north": [16 - x1, 16 - y1, 16 - x0, 16 - y0], "south": [x0, 16 - y1, x1, 16 - y0],
            "west": [z0, 16 - y1, z1, 16 - y0], "east": [16 - z1, 16 - y1, 16 - z0, 16 - y0],
            "up": [x0, z0, x1, z1], "down": [x0, 16 - z1, x1, 16 - z0]}


class Project:
    def __init__(self, block):
        self.block, self.names, self.elements = block, [], []

    def uid(self, what):
        return str(uuid.uuid5(uuid.NAMESPACE_OID, f"block/{self.block}/{what}"))

    def texture(self, value):
        name = block_art.plain(value)
        if name not in self.names:
            self.names.append(name)
        return self.names.index(name)

    def cube(self, what, lo, hi, faces, turn=0):
        picked = {f: faces.get(block_art.look_key(faces, f)) for f in block_art.FACES}
        out = {"uuid": self.uid(what), "name": what, "type": "cube", "box_uv": False, "from": lo, "to": hi,
               "origin": [8, 8, 8], "rotation": [0, turn, 0],
               "faces": {f: {"uv": uv, "texture": None if picked[f] is None else self.texture(picked[f])} for f, uv in uvs(lo, hi).items()}}
        self.elements.append(out)
        return out["uuid"]

    def textures(self):
        out = []
        every = [(name, source(name)) for name in self.names]
        every += [extra for name in self.names for extra in finer(name)]
        for i, (name, path) in enumerate(every):
            with Image.open(path) as image:
                width, height = image.size
            out.append({"uuid": self.uid("texture " + name), "id": str(i), "name": name + ".png", "width": width, "height": height,
                        "uv_width": 16, "uv_height": 16 * height // width,
                        "source": "data:image/png;base64," + base64.b64encode(path.read_bytes()).decode()})
        return out


def build(key, look):
    """一个方块的 (工程文件, 旁注)。"""
    p = Project(key)
    note = {"block": key}
    parts = look.get("parts", {})
    if "boxes" in parts:
        note["boxes"] = {p.cube(f"box{i}", box["from"], box["to"], box["faces"]): i for i, box in enumerate(parts["boxes"])}
    elif "faces" in look:
        note["cube"] = p.cube("block", [0, 0, 0], [16, 16, 16], look["faces"])
    elif "texture" in look:
        for turn in (45, -45):
            p.cube(f"cross{turn}", [1, 0, 8], [15, 16, 8], {"all": look["texture"]}, turn)
    for value in [*look.get("faces", {}).values(), look.get("texture")]:
        if value:
            p.texture(value)  # 立体方块的外观方块贴图也带上，可以一起画
    textures = p.textures()
    model = {"meta": {"format_version": "5.0", "model_format": "free", "box_uv": False}, "name": key,
             "resolution": {"width": 16, "height": 16}, "elements": p.elements,
             "outliner": [e["uuid"] for e in p.elements], "groups": [], "textures": textures}
    note["textures"] = {block_art.stem(t): block_art.mark(block_art.picture(t)) for t in textures}
    return model, note


def export(name, folder=block_art.ART):
    blocks = read_blocks(PACK)
    key = name if name in blocks else "base:" + name
    if key not in blocks:
        near = sorted(k for k in blocks if name in k)
        sys.exit(f"没有方块 {name}" + (f"，相近的有：{' '.join(near[:30])}" if near else ""))
    model, note = build(key, blocks[key])
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / (key.removeprefix("base:").replace(":", ".") + ".bbmodel")
    path.write_text(json.dumps(model, separators=(",", ":")) + "\n", "utf-8")
    path.with_suffix(".json").write_text(json.dumps(note, separators=(",", ":")) + "\n", "utf-8")
    print(path)


def check(folder=block_art.ART):
    blocks = read_blocks(PACK)
    block_art.table(blocks, folder)
    drawn = block_art.painted(folder)
    for name in drawn:
        users = sum(name in json.dumps(look) for look in blocks.values())
        print(f"画过的贴图 {name}" + (f"（{users} 个方块在用，都会变；只想改一个就另起贴图名）" if users > 1 else ""))
    print(f"{len(block_art.files(folder))} 个工程文件可以进游戏，{len(drawn)} 张贴图画过")


def main(args):
    if len(args) > 1 and args[0] == "export":
        for name in args[1:]:
            export(name)
    elif args == ["check"]:
        check()
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
