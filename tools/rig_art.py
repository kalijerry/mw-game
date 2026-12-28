"""`art/` 里的工程文件接进造型生成。只用标准库。

`art/machines/`、`art/ships/` 里的 `<造型名>.bbmodel`（别的目录是别的格式，各有脚本）和脚本造型同名就顶替它，方块、占格照旧；新名字要在旁边放
`<造型名>.json`，写 `blocks`（方块名列表），可选 `size`、`slot`、`voice`。"""
import base64
import json
import math
import sys
from pathlib import Path
from types import SimpleNamespace

from gen_bodies_extent import extent
from rig_model_import import ModelError, rig_groups

ART = Path(__file__).resolve().parent.parent / "art"
FOLDERS = ("machines", "ships")  # 机器造型格式的目录


def files(folder=ART):
    found = {}
    paths = [p for kind in FOLDERS for p in (folder / kind).glob("**/*.bbmodel")] + [*folder.glob("*.bbmodel")]
    for path in sorted(paths):
        if path.stem in found:
            raise ModelError(f"art/ 里有两个 {path.stem}.bbmodel")
        found[path.stem] = path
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


def load(path, original=None):
    """一份工程文件转成的造型；占地、料位、声音默认跟着被顶替的那台。"""
    try:
        groups = rig_groups(json.loads(path.read_text("utf-8")))
        own = note(path)
        rig = {k: v for k, v in (original or {}).items() if k != "groups"}
        rig.update({k: own[k] for k in ("size", "slot", "voice") if k in own})
        rig.setdefault("size", footprint(groups))
        rig["groups"] = groups
        for group in groups:
            for solid in [] if group.get("ops") or group.get("when") else group["solids"]:
                if "box" not in solid or "turn" in solid:
                    continue  # 和 `test_rigs` 同一条规矩：圆柱和斜件可以探出去一点
                lo, hi = extent(solid)
                if any(lo[k] < -1 or hi[k] > rig["size"][k] * 16 + 1 for k in (0, 2)):
                    warn(f"{path.name} 有个不动的方块超出了这台机器占的 {rig['size']} 格（模型要画在原点往东、往南这一侧）：从 {lo} 到 {hi}")
        return rig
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
    return modules


def tiles(folder=ART):
    """工程文件自带的贴图：名字 → PNG 字节（只收 16×16）。"""
    out = {}
    for path in files(folder).values():
        for texture in json.loads(path.read_text("utf-8")).get("textures", []):
            source = texture.get("source") or ""
            if source.startswith("data:image/png;base64,"):
                out[texture["name"].removesuffix(".png")] = base64.b64decode(source.split(",", 1)[1])
    return out
