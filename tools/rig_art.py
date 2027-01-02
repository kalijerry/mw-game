"""`art/` 里的工程文件接进造型生成。只用标准库。

`art/machines/`、`art/ships/` 里的 `<造型名>.bbmodel`（别的目录是别的格式，各有脚本）和脚本造型同名就顶替它，方块、占格照旧；新名字要在旁边放
`<造型名>.json`，写 `blocks`（方块名列表），可选 `size`、`slot`、`voice`。"""
import base64
import json
import math
import re
import sys
from pathlib import Path
from types import SimpleNamespace

from gen_bodies_extent import extent
from rig_model_export import embed
from rig_model_import import ModelError, rig_groups
from rig_skin import is_sheet, layout, paint

ART = Path(__file__).resolve().parent.parent / "art"
FOLDERS = ("machines", "ships")  # 机器造型格式的目录
LOD_SUFFIXES = (("_lod_mid", "mid"), ("_lod_far", "far"))


def split_lod(stem):
    """把 `<造型名>_lod_mid` / `_lod_far` 拆成 `(造型名, 档位)`；普通名字返回 `(stem, None)`。"""
    for suffix, tier in LOD_SUFFIXES:
        if stem.endswith(suffix) and len(stem) > len(suffix):
            return stem.removesuffix(suffix), tier
    return stem, None


def _all_files(folder=ART):
    return sorted([p for kind in FOLDERS for p in (folder / kind).glob("**/*.bbmodel")] + [*folder.glob("*.bbmodel")])


def files(folder=ART):
    found = {}
    for path in _all_files(folder):
        if split_lod(path.stem)[1] is not None:
            continue
        if path.stem in found:
            raise ModelError(f"art/ 里有两个 {path.stem}.bbmodel")
        found[path.stem] = path
    return found


def lod_files(folder=ART):
    """中远档低模覆盖文件：`(基础造型名, "mid"|"far") -> Path`。"""
    found = {}
    for path in _all_files(folder):
        base, tier = split_lod(path.stem)
        if tier is None:
            continue
        key = (base, tier)
        if key in found:
            raise ModelError(f"art/ 里有两个 {base}_lod_{tier}.bbmodel")
        found[key] = path
    return found


def note(path):
    beside = path.with_suffix(".json")
    return json.loads(beside.read_text("utf-8")) if beside.exists() else {}


def footprint(groups):
    """按静止部件推占几格。"""
    far = [1, 1, 1]
    for group in groups:
        if not group.get("ops"):
            for solid in group["solids"]:
                hi = extent(solid)[1]
                far = [max(f, math.ceil((h - 1) / 16)) for f, h in zip(far, hi)]
    return far


_warned = set()


def warn(message):
    """只提示不拦；一次生成里同一句只说一遍。"""
    if message not in _warned:
        _warned.add(message)
        print("提示：" + message, file=sys.stderr)


def sheet_sizes(model):
    """展开贴图的 UV 宽高，按贴图序号。"""
    whole = model.get("resolution", {})
    return {i: (t.get("uv_width") or whole.get("width", 16), t.get("uv_height") or whole.get("height", 16))
            for i, t in enumerate(model.get("textures", [])) if is_sheet(t["name"])}


_SAME = {}


def untouched(name, groups, original):
    """工程文件转出来的造型和脚本造型导出再转回的一样：没人改过，沿用脚本原样（转换会换数字写法、丢多余字段）。"""
    key = (name, repr(groups), repr(original["groups"]))
    if key not in _SAME:
        # 导出会把同名文件夹的部件排到一起；顺序变了的照旧用工程文件里的那份。
        names = [g.get("name") for g in original["groups"]]
        _SAME[key] = [g.get("name") for g in groups] == names and rig_groups(embed(name, original, {})) == groups
    return _SAME[key]


def load(path, original=None):
    """一份工程文件转成的造型；占地、料位、声音默认跟着被顶替的那台。"""
    return read(path, original)[0]


def read(path, original=None):
    """造型、展开图的小块排版、用了几层、工程文件内容。"""
    try:
        model = json.loads(path.read_text("utf-8"))
        groups = rig_groups(model)
        own = note(path)
        rig = {k: v for k, v in (original or {}).items() if k != "groups"}
        rig.update({k: own[k] for k in ("size", "slot", "voice") if k in own})
        rig.setdefault("size", footprint(groups))
        rig["groups"] = groups
        if original and "groups" in original and not sheet_sizes(model) and untouched(path.stem, groups, original):
            rig["groups"] = groups = original["groups"]
        for group in groups:
            for solid in [] if group.get("ops") or group.get("when") else group["solids"]:
                if "box" not in solid or "turn" in solid:
                    continue  # 和 `test_rigs` 同一条规矩：圆柱和斜件可以探出去一点
                lo, hi = extent(solid)
                if any(lo[k] < -1 or hi[k] > rig["size"][k] * 16 + 1 for k in (0, 2)):
                    warn(f"{path.name} 有个不动的方块超出了这台机器占的 {rig['size']} 格（模型要画在原点往东、往南这一侧）：从 {lo} 到 {hi}")
        rig["sheets"] = sheet_sizes(model)
        if rig["sheets"] and not re.fullmatch(r"[a-z0-9_]+", path.stem):
            raise ModelError("带展开贴图的工程文件，文件名只用小写英文数字下划线")
        places, pages = layout(path.stem, rig)
        return rig, places, pages, model
    except (ModelError, KeyError, IndexError, json.JSONDecodeError) as error:
        raise ModelError(f"{path.name}：{error}") from error


def apply(modules, folder=ART):
    """脚本主题加上 `art/`：同名的换掉造型，新名字归到 `art` 主题。"""
    found = files(folder)
    for module in modules.values():
        for name in [n for n in found if n in module.RIGS]:
            make, path = module.RIGS[name], found.pop(name)
            module.RIGS[name] = lambda make=make, path=path: load(path, make())
    if found:
        blocks = {}
        for name, path in found.items():
            for block in note(path).get("blocks") or ():
                blocks[block] = name
            if name not in blocks.values():
                raise ModelError(f"{path.name} 是新造型，旁边的 {name}.json 要写 blocks")
        rigs = {name: lambda path=path: load(path) for name, path in found.items()}
        modules["art"] = SimpleNamespace(RIGS=rigs, BLOCKS=blocks, CELLS="shape")
    for (base, tier), path in lod_files(folder).items():
        owner = next((m for m in modules.values() if base in m.RIGS), None)
        if owner is None:
            raise ModelError(f"{path.name}：找不到对应的精细造型 {base}")
        make = owner.RIGS[base]
        field = f"lod_{tier}"

        def _with_lod(make=make, path=path, field=field):
            rig = dict(make())
            rig[field] = load(path, {"size": rig["size"]})["groups"]
            return rig

        owner.RIGS[base] = _with_lod
    return modules


def tiles(folder=ART):
    """工程文件自带的现成材质（`rig_` 开头的新材质）：名字 → PNG 字节。"""
    out = {}
    for path in [*files(folder).values(), *lod_files(folder).values()]:
        for texture in json.loads(path.read_text("utf-8")).get("textures", []):
            source = texture.get("source") or ""
            if not is_sheet(texture["name"]) and source.startswith("data:image/png;base64,"):
                out[texture["name"].removesuffix(".png")] = base64.b64decode(source.split(",", 1)[1])
    return out


def sheet_tiles(size=16, folder=ART):
    """展开贴图切出的材质层：名字 → `size` 见方的图（要 Pillow）。"""
    out = {}
    all_paths = [*files(folder).items(), *((p.stem, p) for p in lod_files(folder).values())]
    for name, path in all_paths:
        if not sheet_sizes(json.loads(path.read_text("utf-8"))):
            continue
        _, places, pages, model = read(path, {"size": [4096] * 3})  # 这里只要贴图，占地不查
        images = {i: t.get("source") for i, t in enumerate(model.get("textures", []))}
        try:
            out.update(paint(name, places, pages, images, size))
        except ValueError as error:
            raise ModelError(f"{path.name}：{error}") from error
    return out
