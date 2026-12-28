#!/usr/bin/env python3
"""多方块建筑的长方体清单和建模软件工程文件（`.bbmodel`）互转：一格 = 16 单位的一个方块。

    python3 -B tools/blueprint_model.py export <清单名或路径> [输出目录]   # 默认 art/buildings/
    python3 -B tools/blueprint_model.py import <文件.bbmodel> [清单路径]    # 写回清单
    python3 -B tools/blueprint_model.py check <文件.bbmodel>…             # 画法对不对

画法见 `art/README.md`。`art/buildings/` 里有同名工程文件时，生成脚本写清单以它为准。"""
import json
import sys
import uuid
from pathlib import Path

import blueprint_art
import blueprint_cells
from box_list import _boxes
from pack_tables import read_blocks

ROOT = Path(__file__).resolve().parent.parent
ART = ROOT / "art" / "buildings"
LISTS = ("crates/mw-factory-host/data/prints", "crates/mw-structure/data", "client/play/data",
         "client/showcase/data", "client/showcase/data/campus", "docs/design/art/samples/multiblock")


class ModelError(ValueError):
    pass


def find(name):
    """清单名或路径 → 清单文件。"""
    if Path(name).is_file():
        return Path(name)
    found = [ROOT / d / f"{name}.txt" for d in LISTS if (ROOT / d / f"{name}.txt").is_file()]
    if len(found) != 1:
        every = sorted(p.stem for d in LISTS for p in (ROOT / d).glob("*.txt"))
        raise ModelError(f"找不到唯一的清单 {name}，可选：{' '.join(every)}")
    return found[0]


def model(name, groups):
    """分组格子 → 工程文件内容。同键的格子并成尽量大的长方体。"""
    known = read_blocks(blueprint_art.PACK)
    pictures, faces_of, elements, outliner, bones = {}, {}, [], [], []
    count = 0

    def uid():
        nonlocal count
        count += 1
        return str(uuid.uuid5(uuid.NAMESPACE_OID, f"{name}/{count}"))

    for group, cells in groups.items():
        children = []
        for key, x0, y0, z0, x1, y1, z1 in _boxes(cells):
            if key not in faces_of:
                new, faces_of[key] = blueprint_art.textures(key, known)
                pictures.update(new)
            order = list(pictures)
            element = {
                "uuid": uid(), "name": key, "type": "cube", "box_uv": False,
                "from": [16 * x0, 16 * y0, 16 * z0], "to": [16 * (x1 + 1), 16 * (y1 + 1), 16 * (z1 + 1)],
                "origin": [0, 0, 0],
                "faces": {f: {"uv": [0, 0, 16, 16], "texture": order.index(t)} for f, t in faces_of[key].items()},
            }
            if key == "air":  # 挖空用的，默认藏起来，免得挡住里面
                element["visibility"] = False
            elements.append(element)
            children.append(element["uuid"])
        if group:
            bone = {"uuid": uid(), "name": group, "origin": [0, 0, 0], "rotation": [0, 0, 0]}
            bones.append(bone)
            outliner.append({"uuid": bone["uuid"], "isOpen": False, "children": children})
        else:
            outliner += children
    return {
        "meta": {"format_version": "5.0", "model_format": "free", "box_uv": False},
        "name": name, "resolution": {"width": 16, "height": 16},
        "elements": elements, "groups": bones, "outliner": outliner,
        "textures": [{"uuid": uid(), "id": str(i), "name": n + ".png", "width": 16, "height": 16,
                      "uv_width": 16, "uv_height": 16, "source": data}
                     for i, (n, data) in enumerate(pictures.items())],
    }


def key_of(element, textures):
    """一个方块是什么：看贴的材质（`#` 后面是面名），没贴材质才看名字。"""
    used = set()
    for face in element.get("faces", {}).values():
        index = face.get("texture")
        if index is not None and index is not False:
            used.add(textures[index].removesuffix(".png").split("#")[0])
    if len(used) > 1:
        raise ModelError(f"{element.get('name')}：一个长方体贴了几种方块的材质：{'、'.join(sorted(used))}")
    return used.pop() if used else element["name"]


def cells_of(element, who):
    """长方体盖住的格子范围 `(低角, 高角)`，高角不含。"""
    if element.get("type", "cube") != "cube":
        raise ModelError(f"{who}：建筑只能用长方体")
    if any(abs(r) > 1e-4 for r in element.get("rotation", ())) or element.get("inflate"):
        raise ModelError(f"{who}：建筑里的长方体不能转角度或膨胀")
    lo, hi = [], []
    for a, b in zip(element["from"], element["to"]):
        a, b = sorted((a / 16, b / 16))
        if abs(a - round(a)) > 1e-4 or abs(b - round(b)) > 1e-4 or round(a) == round(b):
            where = [element["from"], element["to"]]
            raise ModelError(f"{who}：角要落在整格上（16 的倍数），厚度至少一格：{where}")
        lo.append(round(a))
        hi.append(round(b))
    return lo, hi


def groups_of(data):
    """工程文件 → `{组名: {(x, y, z): 键}}`。"""
    textures = [t["name"] for t in data.get("textures", [])]
    elements = {e["uuid"]: e for e in data.get("elements", [])}
    bones = {g["uuid"]: g for g in data.get("groups", [])}
    groups, taken = {}, {}

    def walk(nodes, group):
        for node in nodes:
            if isinstance(node, dict):
                inner = {**node, **bones.get(node["uuid"], {})}["name"]
                if group and inner != group:
                    raise ModelError(f"组 {inner} 套在 {group} 里面：建筑的组只分一层")
                walk(node.get("children", []), inner)
                continue
            element = elements[node]
            who = element.get("name") or node
            key, (lo, hi) = key_of(element, textures), cells_of(element, who)
            cells = groups.setdefault(group, {})
            for x in range(lo[0], hi[0]):
                for y in range(lo[1], hi[1]):
                    for z in range(lo[2], hi[2]):
                        if (group, x, y, z) in taken:  # 组是分层的，后面的组可以盖住前面的
                            raise ModelError(f"{who}：和 {taken[group, x, y, z]} 叠在格子 {(x, y, z)} 上")
                        taken[group, x, y, z] = who
                        cells[x, y, z] = key

    walk(data.get("outliner", []), "")
    return groups


def load(path):
    try:
        return groups_of(json.loads(Path(path).read_text("utf-8")))
    except (ModelError, KeyError, IndexError, json.JSONDecodeError) as error:
        raise ModelError(f"{Path(path).name}：{error}") from error


def merged(text, groups):
    """把工程文件的格子套进清单；逐格没变就原样返回。"""
    head, old, tail = blueprint_cells.parse(text)
    return text if blueprint_cells.same(old, groups) else blueprint_cells.write(head, groups, tail)


def export(name, folder=ART):
    source = find(name)
    groups = blueprint_cells.parse(source.read_text("utf-8"))[1]
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / f"{source.stem}.bbmodel"
    path.write_text(json.dumps(model(source.stem, groups), ensure_ascii=False, separators=(",", ":")) + "\n", "utf-8")
    return path


def bring_back(path, target=None):
    path = Path(path)
    target = Path(target) if target else find(path.stem)
    text = target.read_text("utf-8") if target.exists() else ""
    groups = load(path)
    target.write_text(merged(text, groups), "utf-8")
    return target, sum(map(len, groups.values()))


def main(args):
    if len(args) in (2, 3) and args[0] == "export":
        print(export(args[1], *map(Path, args[2:])))
    elif len(args) in (2, 3) and args[0] == "import":
        target, cells = bring_back(*args[1:])
        print(f"写好 {target}：{cells} 格")
    elif len(args) > 1 and args[0] == "check":
        for path in args[1:]:
            groups = load(path)
            print(f"{Path(path).name}：可以转回，{len(groups)} 组 {sum(map(len, groups.values()))} 格")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except ModelError as error:
        sys.exit(str(error))
