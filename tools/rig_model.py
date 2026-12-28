#!/usr/bin/env python3
"""机器造型和建模软件工程文件互转。

    python3 -B tools/rig_model.py export <造型名> [输出目录]   # 默认 art/machines/
    python3 -B tools/rig_model.py check <文件.bbmodel>…        # 能不能进游戏

改好的文件放在 `art/` 下，再跑 `gen_bodies.py` 和 `gen_default_pack.py`。约定见 `art/README.md`。"""
import base64
import io
import json
import sys
from pathlib import Path

import rig_art
from pack_rig_topics import topics
from rig_model_export import embed
from rig_skin import paint


def images():
    """脚本画的造型材质，转成工程文件里内嵌的图片（要 Pillow）。"""
    from pack_rig_tiles import tiles

    from pack_naval_tiles import tiles as naval

    out = {}
    for name, image in {**tiles(16), **naval()}.items():
        buffer = io.BytesIO()
        image.save(buffer, "PNG")
        out[name] = "data:image/png;base64," + base64.b64encode(buffer.getvalue()).decode()
    return out


def export(name, folder):
    rigs = {n: make for module in topics().values() for n, make in module.RIGS.items()}
    if name not in rigs:
        near = sorted(n for n in rigs if name in n)
        sys.exit(f"没有造型 {name}" + (f"，相近的有：{' '.join(near[:30])}" if near else ""))
    rig = rigs[name]()
    pictures = images()
    pictures.update({n: "data:image/png;base64," + base64.b64encode(b).decode() for n, b in rig_art.tiles().items()})
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / f"{name}.bbmodel"
    path.write_text(json.dumps(embed(name, rig, pictures), separators=(",", ":")) + "\n", "utf-8")
    print(path)


def main(args):
    if len(args) in (2, 3) and args[0] == "export":
        export(args[1], Path(args[2]) if len(args) == 3 else rig_art.ART / "machines")
    elif len(args) > 1 and args[0] == "check":
        rigs = {n: make for module in topics().values() for n, make in module.RIGS.items()}
        for path in map(Path, args[1:]):
            rig, places, pages, model = rig_art.read(path, rigs[path.stem]() if path.stem in rigs else None)
            if pages:  # 展开图真画一遍，全透明的面在这里报
                images = {i: t.get("source") for i, t in enumerate(model["textures"])}
                try:
                    paint(path.stem, places, pages, images)
                except ValueError as error:
                    sys.exit(f"{path.name}：{error}")
            solids = sum(len(g["solids"]) for g in rig["groups"])
            print(f"{path.name}：可以进游戏，占 {rig['size']} 格，{len(rig['groups'])} 组 {solids} 个部件" + (f"，展开图拼成 {pages} 张整块贴图" if pages else ""))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
