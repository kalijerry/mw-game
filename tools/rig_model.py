#!/usr/bin/env python3
"""机器造型和建模软件工程文件互转。

    python3 -B tools/rig_model.py export <造型名> [--lod mid|far] [输出目录]   # 默认 art/machines/
    python3 -B tools/rig_model.py check <文件.bbmodel>…                        # 能不能进游戏

改好的文件放在 `art/` 下，再跑 `gen_bodies.py` 和 `gen_default_pack.py`（低模覆盖只需跑 `gen_default_pack.py`）。约定见 `art/README.md`。"""
import base64
import io
import json
import sys
from pathlib import Path

import rig_art
from pack_rig_topics import topics
from rig_lod_simplify import TIERS, simplify_rig, validate_lod_override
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


def _parse_export_args(rest):
    lod, positional = None, []
    idx = 0
    while idx < len(rest):
        arg = rest[idx]
        if arg == "--lod" and idx + 1 < len(rest):
            lod = rest[idx + 1]
            idx += 2
        elif arg.startswith("--lod="):
            lod = arg.split("=", 1)[1]
            idx += 1
        elif arg.startswith("--"):
            sys.exit(__doc__)
        else:
            positional.append(arg)
            idx += 1
    if len(positional) not in (1, 2) or (lod is not None and lod not in TIERS):
        sys.exit(__doc__)
    folder = Path(positional[1]) if len(positional) == 2 else rig_art.ART / "machines"
    return positional[0], folder, lod


def export(name, folder, lod=None):
    rigs = {n: make for module in topics().values() for n, make in module.RIGS.items()}
    if name not in rigs:
        near = sorted(n for n in rigs if name in n)
        sys.exit(f"没有造型 {name}" + (f"，相近的有：{' '.join(near[:30])}" if near else ""))
    rig = rigs[name]()
    out_name = name
    if lod is not None:
        if lod not in TIERS:
            sys.exit(f"未知细节档位 {lod}（应为 mid 或 far）")
        rig = simplify_rig(rig, lod)
        out_name = f"{name}_lod_{lod}"
    pictures = images()
    pictures.update({n: "data:image/png;base64," + base64.b64encode(b).decode() for n, b in rig_art.tiles().items()})
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / f"{out_name}.bbmodel"
    path.write_text(json.dumps(embed(out_name, rig, pictures), separators=(",", ":")) + "\n", "utf-8")
    print(path)


def main(args):
    if args and args[0] == "export":
        name, folder, lod = _parse_export_args(args[1:])
        export(name, folder, lod)
    elif len(args) > 1 and args[0] == "check":
        rigs = {n: make for module in topics().values() for n, make in module.RIGS.items()}
        for path in map(Path, args[1:]):
            base, tier = rig_art.split_lod(path.stem)
            if tier is not None:
                if base not in rigs:
                    sys.exit(f"{path.name}：找不到对应的精细造型 {base}")
                base_rig = rigs[base]()
                rig, places, pages, model = rig_art.read(path, {"size": base_rig["size"]})
                if pages:
                    images_map = {i: t.get("source") for i, t in enumerate(model["textures"])}
                    try:
                        paint(path.stem, places, pages, images_map)
                    except ValueError as error:
                        sys.exit(f"{path.name}：{error}")
                try:
                    diff = validate_lod_override(path.name, base_rig, rig, tier)
                except ValueError as error:
                    sys.exit(str(error))
                solids = sum(len(g["solids"]) for g in rig["groups"])
                print(
                    f"{path.name}：可以进游戏（覆盖 {base} 的 {tier} 档），{len(rig['groups'])} 组 {solids} 个部件，最大外框偏差 {diff:.2f}"
                    + (f"，展开图拼成 {pages} 张整块贴图" if pages else "")
                )
                continue
            rig, places, pages, model = rig_art.read(path, rigs[path.stem]() if path.stem in rigs else None)
            if pages:  # 展开图真画一遍，全透明的面在这里报
                images_map = {i: t.get("source") for i, t in enumerate(model["textures"])}
                try:
                    paint(path.stem, places, pages, images_map)
                except ValueError as error:
                    sys.exit(f"{path.name}：{error}")
            solids = sum(len(g["solids"]) for g in rig["groups"])
            print(f"{path.name}：可以进游戏，占 {rig['size']} 格，{len(rig['groups'])} 组 {solids} 个部件" + (f"，展开图拼成 {pages} 张整块贴图" if pages else ""))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
