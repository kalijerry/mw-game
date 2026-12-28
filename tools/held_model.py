#!/usr/bin/env python3
"""手里拿的弓、弩、箭、剑和工具：导出成建模软件工程文件，改完转回游戏。

    python3 -B tools/held_model.py export <名字> [输出目录]   # 默认 art/items/
    python3 -B tools/held_model.py apply                      # 把 art/items/ 里的文件转进游戏
    python3 -B tools/held_model.py check <文件.bbmodel>…      # 能不能进游戏

名字就是 `client/src/voxel/held/gear/models/` 下的文件名。约定见 `art/README.md`。"""
import base64
import io
import json
import sys
from pathlib import Path

from held_model_convert import export, load

ROOT = Path(__file__).resolve().parent.parent
MODELS = ROOT / "client/src/voxel/held/gear/models"
ART = ROOT / "art/items"


def read(path):
    return json.loads(path.read_text("utf-8"))


def text(model):
    """一行一个部件，改动在评审里看得清。"""
    parts = []
    for key in ("bones", "boxes", "points"):
        lines = ",\n".join("  " + json.dumps(item, separators=(", ", ": ")) for item in model[key])
        parts.append(f' "{key}": [\n{lines}\n ]' if lines else f' "{key}": []')
    return "{\n" + ",\n".join(parts) + "\n}\n"


def names():
    return sorted(p.stem for p in MODELS.glob("*.json"))


def converted(path):
    if path.stem not in names():
        sys.exit(f"{path.name}：文件名要是现有器具之一：{' '.join(names())}")
    return load(read(path))


def images():
    """游戏里这些器具的材质图（要 Pillow）。"""
    from pack_gear import gear_tiles

    out = {}
    for name, image in gear_tiles(16).items():
        buffer = io.BytesIO()
        image.save(buffer, "PNG")
        out[name] = "data:image/png;base64," + base64.b64encode(buffer.getvalue()).decode()
    return out


def main(args):
    if len(args) in (2, 3) and args[0] == "export":
        if args[1] not in names():
            sys.exit(f"没有器具 {args[1]}，有：{' '.join(names())}")
        folder = Path(args[2]) if len(args) == 3 else ART
        folder.mkdir(parents=True, exist_ok=True)
        path = folder / f"{args[1]}.bbmodel"
        model = export(args[1], read(MODELS / f"{args[1]}.json"), images())
        path.write_text(json.dumps(model, separators=(",", ":")) + "\n", "utf-8")
        print(path)
    elif args == ["apply"]:
        for path in sorted(ART.glob("*.bbmodel")):
            target = MODELS / f"{path.stem}.json"
            target.write_text(text(converted(path)), "utf-8")
            print(f"{path.name} → {target.relative_to(ROOT)}")
    elif len(args) > 1 and args[0] == "check":
        for path in map(Path, args[1:]):
            model = converted(path)
            print(f"{path.name}：可以进游戏，{len(model['boxes'])} 个部件")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
