"""`art/creatures/`、`art/players/` 里的工程文件接进默认包生成。

`<名字>.bbmodel` 顶替脚本画的同名造型：部件和骨骼轴点以文件为准，动作、趴下高度等照旧。
贴图只有画得和脚本不一样的才算数。"""
import io
import json
from pathlib import Path
from types import SimpleNamespace

from PIL import Image

from entity_model_import import entry_of
from rig_model_import import ModelError

ART = Path(__file__).resolve().parent.parent / "art"
FOLDERS = {"creatures": "creatures", "players": "players"}
CREATURE_SLOTS = ("coat", "under", "trim", "dark", "accent", "eye")
PLAYER_SLOTS = ("face", "skin", "hair", "coat", "coat_front", "coat_back", "sleeve",
                "pants", "boot", "glove", "accent", "metal", "pack", "lens")
# 用别人贴图的内置种类。
SHARED_SKIN = {"mount": "dairy"}


def baseline():
    """脚本画的全部造型和贴图（16 像素）。"""
    from pack_creature_models import creature_models
    from pack_creatures import creature_tiles
    from pack_player import player_tiles
    from pack_player_models import player_models

    return SimpleNamespace(
        models={"creatures": creature_models()["models"], "players": player_models()["models"]},
        tiles={**creature_tiles(16), **player_tiles(16)},
    )


def tile_names(base, kind, key):
    """槽名 → 贴图名。"""
    if kind == "players":
        return {s: f"player_{key}_{s}" for s in PLAYER_SLOTS}
    own = base.models[kind][key].get("tiles")
    if own:
        return {s: t.removeprefix("base:") for s, t in zip(CREATURE_SLOTS, own)}
    return {s: f"creature_{SHARED_SKIN.get(key, key)}_{s}" for s in CREATURE_SLOTS}


def whole(base, kind, key):
    """补齐 `extends` 之后的 (骨骼, 继承来的部件)。"""
    entry = base.models[kind][key]
    if "extends" not in entry:
        return entry.get("bones", {}), []
    bones, parts = whole(base, kind, entry["extends"])
    return {**bones, **entry.get("bones", {})}, parts + base.models[kind][entry["extends"]]["parts"]


def snap(value, old):
    """和原来的数差不到千分之一的，沿用原来的：换算和另存的零头不算改动。"""
    if isinstance(value, list) and isinstance(old, list) and len(value) == len(old):
        return [snap(v, o) for v, o in zip(value, old)]
    if isinstance(value, dict) and isinstance(old, dict):
        return {k: snap(v, old.get(k)) for k, v in value.items()}
    if isinstance(value, (int, float)) and isinstance(old, (int, float)) and abs(value - old) < 1e-3:
        return old
    return value


def read(base, path):
    """一份工程文件 → (类别, 造型条目, {贴图名: 改过的图})。"""
    key = path.stem
    kind = next((k for k in FOLDERS if key in base.models[k]), None)
    if not kind:
        raise ModelError(f"{path.name}：游戏里没有叫 {key} 的生物或人物（新种类要先由程序登记）")
    slots = PLAYER_SLOTS if kind == "players" else CREATURE_SLOTS
    original = base.models[kind][key]
    try:
        bones, parts, pictures = entry_of(json.loads(path.read_text("utf-8")), slots, whole(base, kind, key)[0])
    except (ModelError, KeyError, IndexError, json.JSONDecodeError) as error:
        raise ModelError(f"{path.name}：{error}") from error
    before, inherited = whole(base, kind, key)
    olds = {p["name"]: p for p in inherited + original["parts"]}
    bones = snap(bones, before)
    parts = [snap(p, olds.get(p["name"])) for p in parts]
    entry = dict(original)
    if "bones" in original or bones != before:
        entry["bones"] = bones
    entry["parts"] = parts
    names, painted = tile_names(base, kind, key), {}
    own = list(original.get("tiles", ()))
    for slot, png in pictures.items():
        image = Image.open(io.BytesIO(png)).convert("RGBA")
        if image.size != (16, 16):
            raise ModelError(f"{path.name}：贴图 {slot} 要 16×16，现在是 {image.size[0]}×{image.size[1]}")
        name = names[slot]
        if image.tobytes() == base.tiles[name].convert("RGBA").tobytes():
            continue
        if own:  # 野生动物共用色板：改了就另起一张，只影响这一种
            name = f"creature_{key}_{slot}"
            own[CREATURE_SLOTS.index(slot)] = "base:" + name
        painted[name] = image
    if own:
        entry["tiles"] = own
    return kind, entry, painted


def apply(out, size, folder=ART):
    """把 `folder` 里的工程文件盖到刚生成的默认包 `out` 上。"""
    paths = [p for sub in FOLDERS.values() for p in sorted((folder / sub).glob("*.bbmodel"))]
    if not paths:
        return
    out, base, books, painted = Path(out), baseline(), {}, {}
    for path in paths:
        if path.parent.name == "players" and path.stem not in base.models["players"]:
            continue  # 衣橱衣物，归 `outfit_art`
        kind, entry, pictures = read(base, path)
        if path.parent.name != FOLDERS[kind]:
            raise ModelError(f"{path.name} 要放在 art/{FOLDERS[kind]}/")
        if kind not in books:
            books[kind] = json.loads((out / "models" / f"{kind}.json").read_text("utf-8"))
        books[kind]["models"][path.stem] = entry
        for name, image in pictures.items():
            if name in painted and painted[name][0].tobytes() != image.tobytes():
                raise ModelError(f"{path.name} 和 {painted[name][1]} 把同一张贴图 {name} 画得不一样")
            painted[name] = (image, path.name)
    for kind, book in books.items():
        (out / "models" / f"{kind}.json").write_text(json.dumps(book, indent=2) + "\n", "utf-8")
    for name, (image, _) in painted.items():
        image.resize((size, size), Image.NEAREST).save(out / "textures" / "item" / f"{name}.png")
