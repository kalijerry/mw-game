"""衣橱衣物：`art/players/<造型名>.bbmodel` 加旁边的 `<造型名>.json` ↔ `models/wardrobe.json` 的一项。

部件和关节以工程文件为准；名字、基础外观、是否整身替换写在旁注里。衣物没有自己的贴图，
用基础外观的那套。旁注加工程文件就能添一件新衣物，不用写程序。"""
import json
import re
from pathlib import Path

from entity_art import ART, PLAYER_SLOTS, baseline, read as read_entity, snap, tile_names, whole
from outfit_model_import import outfit_of, same_turn
from rig_model_import import ModelError

WARDROBE = Path(__file__).resolve().parent.parent / "assets/packs/default/models/wardrobe.json"


def wardrobe():
    return json.loads(WARDROBE.read_text("utf-8"))["models"]


def is_outfit(base, path):
    path = Path(path)
    return path.stem not in base.models["players"] and (path.stem in wardrobe() or path.with_suffix(".json").exists())


def style_look(base, style, folder=ART):
    """基础外观现在的样子：(骨骼, 部件, 槽→贴图)。`art/players/` 里改过的算数。"""
    bones, _ = whole(base, "players", style)
    parts = base.models["players"][style]["parts"]
    pictures = {s: base.tiles[n] for s, n in tile_names(base, "players", style).items()}
    path = folder / "players" / f"{style}.bbmodel"
    if path.exists():
        _, entry, painted = read_entity(base, path)
        bones, parts = entry["bones"], entry["parts"]
        pictures.update({s: painted[n] for s, n in tile_names(base, "players", style).items() if n in painted})
    return bones, parts, pictures


def note(path):
    beside = Path(path).with_suffix(".json")
    if beside.exists():
        return json.loads(beside.read_text("utf-8"))
    old = wardrobe().get(Path(path).stem)
    if old is None:
        raise ModelError(f"{Path(path).name}：新衣物旁边要放 {beside.name}，写 name 和 style")
    return {k: old[k] for k in ("name", "style", "replace") if k in old}


def keep(joint, old):
    """转法一样的关键帧沿用原来的写法。"""
    out = snap(joint, old)
    mine, theirs = joint.get("keys", []), (old or {}).get("keys", [])
    if len(mine) == len(theirs) and all(abs(a[0] - b[0]) < 1e-3 and same_turn(a[1:], b[1:]) for a, b in zip(mine, theirs)):
        if theirs:
            out["keys"] = theirs
    return out


def read(base, path, folder=ART):
    """一份工程文件 → (造型名, 衣橱条目, 提醒)。"""
    path = Path(path)
    key = path.stem
    if not re.fullmatch(r"[a-z0-9_-]{1,48}", key) or key in base.models["players"]:
        raise ModelError(f"{path.name}：衣物名只能用小写英文、数字、下划线和短横，且不能和基础外观同名")
    try:
        own = note(path)
        style, name = own.get("style"), own.get("name")
        if style not in base.models["players"]:
            raise ModelError(f"style 要写基础外观之一：{' '.join(base.models['players'])}")
        if not isinstance(name, str) or not name.strip() or len(name) > 32:
            raise ModelError("name 要写 1 到 32 个字的显示名")
        bones, _, pictures = style_look(base, style, folder)
        model = json.loads(path.read_text("utf-8"))
        joints, parts, painted = outfit_of(model, PLAYER_SLOTS, bones, pictures)
    except (ModelError, KeyError, IndexError, TypeError, json.JSONDecodeError) as error:
        raise ModelError(f"{path.name}：{error}") from error
    old = wardrobe().get(key, {})
    joint_olds = {j["name"]: j for j in old.get("joints", [])}
    part_olds = {p["name"]: p for p in old.get("parts", [])}
    entry = {"name": name, "style": style}
    if "replace" in own:
        entry["replace"] = own["replace"]
    if joints:
        entry["joints"] = [keep(j, joint_olds.get(j["name"])) for j in joints]
    entry["parts"] = [snap(p, part_olds.get(p["name"])) for p in parts]
    warnings = [f"贴图 {s} 是和 {style} 共用的，衣物里画的不会生效；要改请改 art/players/{style}.bbmodel" for s in painted]
    return key, entry, warnings


def dumps(book):
    """和手写原稿一样：一个关节、一个部件占一行。"""
    one = lambda v: json.dumps(v, ensure_ascii=False, separators=(",", ":"))
    models = []
    for key, entry in book["models"].items():
        fields = []
        for name, value in entry.items():
            if isinstance(value, list):
                value = "[\n" + ",\n".join("        " + one(v) for v in value) + "\n      ]"
            else:
                value = one(value)
            fields.append(f"      {one(name)}: {value}")
        models.append(f"    {one(key)}: {{\n" + ",\n".join(fields) + "\n    }")
    head = "".join(f"  {one(k)}: {one(v)},\n" for k, v in book.items() if k != "models")
    return "{\n" + head + '  "models": {\n' + ",\n".join(models) + "\n  }\n}\n"


def apply(out, folder=ART):
    """把 `folder` 里的衣物盖到默认包 `out` 的衣橱上；没有实际改动就不动文件。"""
    found = sorted((folder / "players").glob("*.bbmodel"))
    if not found:
        return
    base = baseline()
    paths = [p for p in found if p.stem not in base.models["players"]]
    target = Path(out) / "models" / "wardrobe.json"
    book = json.loads(target.read_text("utf-8"))
    before = json.dumps(book, sort_keys=True)
    for path in paths:
        key, entry, warnings = read(base, path, folder)
        for warning in warnings:
            print(f"{path.name}：{warning}")
        book["models"][key] = entry
    if json.dumps(book, sort_keys=True) != before:
        target.write_text(dumps(book), "utf-8")
