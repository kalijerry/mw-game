"""美术总目录里有哪些东西。`art/` 里有的直接用原件，没有的由各互转脚本现导出，不手工维护清单。

每一项是 `(种类, 文件名, 中文名, 工程文件文字, 旁注文字或 None, 是不是原件)`。新的种类合进来后在这里加一个来源；
它放进 `art/` 的原件不加也会出现。"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ART = ROOT / "art"
PACK = ROOT / "assets/packs/default"
FOLDERS = {"ships": "军舰", "machines": "机器", "blocks": "方块", "buildings": "多方块建筑",
           "items": "手持器具", "creatures": "生物", "players": "人物", "textures": "平面贴图"}


CJK = "\u4e00-\u9fff"
# 名字散在几处：内容表里的 `("键", "名"`、数据文件里的 `"键": "名"`。同一个键以靠前的来源为准。
PAIRS = (("crates/mw-fauna/data/*.json", rf'"key":\s*"([a-z0-9_]+)",\s*"zh":\s*"([^"]+)"'),
         ("crates/*/src/**/*.rs", rf'\(\s*"(?:base:)?([a-z0-9_]+)",\s*"([^"\n{{}}]*[{CJK}][^"\n{{}}]*)"'),
         ("crates/*/data/**/*.json", rf'"(?:base:)?([a-z0-9_]+)":\s*"([^"\n]{{0,11}}[{CJK}][^"\n]{{0,11}})"'))


class Names(dict):
    """键（不带 `base:`）→ 中文名；带档位的键没单独起名时用“名字 T几”。"""

    def get(self, key, default=None):
        if key in self:
            return self[key]
        tier = re.fullmatch(r"(.+)_t(\d+)", key)
        return f"{self[tier[1]]} T{tier[2]}" if tier and tier[1] in self else default


def chinese():
    out = Names()

    def take(pairs):
        for key, value in pairs:
            out.setdefault(key.removeprefix("base:"), value)

    path = ROOT / "crates/mw-content/data/names-zh.json"
    if path.exists():
        take(json.loads(path.read_text("utf-8")).items())
    for path in [PACK / "lang/zh_cn.txt", *sorted((PACK / "lang/zh_cn").glob("*.txt"))]:
        take(re.findall(r"^item\.([\w:.]+) *= *(.+?) *$", path.read_text("utf-8"), re.M))
    for where, pattern in PAIRS:
        for path in sorted(ROOT.glob(where)):
            if "test" not in path.as_posix():
                take(re.findall(pattern, path.read_text("utf-8")))
    return out


def ship_notes():
    """`art/ships/README.md` 表格里写的每份样稿是什么。"""
    readme = ART / "ships/README.md"
    out = {}
    for line in readme.read_text("utf-8").splitlines() if readme.exists() else []:
        cells = line.split("|")
        if len(cells) >= 3:
            for name in re.findall(r"`(\w+)\.bbmodel`", cells[1]):
                out[name] = re.split("[。：]", cells[2].strip())[0]
    return out


def compact(model):
    return json.dumps(model, separators=(",", ":"), ensure_ascii=False) + "\n"


def originals(names):
    """`art/` 里已经有的原件。"""
    ships = ship_notes()
    for path in sorted(ART.rglob("*.bbmodel")):
        kind = path.relative_to(ART).parts[0]
        # 平面贴图不同包、不同目录里有同名的，用相对路径区分。
        stem = path.relative_to(ART / kind).with_suffix("").as_posix() if kind == "textures" else path.stem
        beside = path.with_suffix(".json")
        note = beside.read_text("utf-8") if beside.exists() else None
        yield kind, stem, ships.get(stem) or names.get(path.stem, stem), path.read_text("utf-8"), note, True


def painted(names):
    """`art/textures/` 里直接交 PNG 的原件，包成工程文件给人打开。"""
    import texture_model

    for path in sorted((ART / "textures").rglob("*.png")):
        stem = path.relative_to(ART / "textures").with_suffix("").as_posix()
        yield "textures", stem, names.get(path.stem, stem), compact(texture_model.project(path.stem, path)), None, True


def rigs(names, have):
    import rig_art
    import rig_model
    from pack_rig_topics import topics
    from rig_model_export import embed

    pictures = rig_model.images()
    for topic, module in topics().items():
        blocks = {}
        for block, rig in getattr(module, "BLOCKS", {}).items():
            blocks.setdefault(rig, block.removeprefix("base:"))
        kind = "ships" if topic.startswith("naval") else "machines"
        for name, make in module.RIGS.items():
            if (kind, name) not in have and ("machines", name) not in have:
                title = names.get(blocks.get(name, name), names.get(name, name))
                yield kind, name, title, compact(embed(name, make(), pictures)), None, False


def shaped():
    """外观是机器造型的方块：它们在“机器”里，不再按方块列一遍。"""
    from pack_rig_topics import topics

    return {block.removeprefix("base:") for module in topics().values() for block in getattr(module, "BLOCKS", {})}


def blocks(names, have):
    import block_model
    from pack_tables import read_blocks

    skip = shaped()
    for key, look in read_blocks(PACK).items():
        short = key.removeprefix("base:")
        stem = short.replace(":", ".")
        if ("blocks", stem) not in have and short not in skip:
            model, note = block_model.build(key, look)
            yield "blocks", stem, names.get(short, short), compact(model), compact(note), False


def buildings(names, have):
    import blueprint_cells
    import blueprint_model

    for folder in blueprint_model.LISTS:
        for path in sorted((ROOT / folder).glob("*.txt")):
            if ("buildings", path.stem) not in have:
                groups = blueprint_cells.parse(path.read_text("utf-8"))[1]
                model = blueprint_model.model(path.stem, groups)
                yield "buildings", path.stem, names.get(path.stem, path.stem), compact(model), None, False


def held(names, have):
    import held_model

    pictures = held_model.images()
    for name in held_model.names():
        if ("items", name) not in have:
            model = held_model.export(name, held_model.read(held_model.MODELS / f"{name}.json"), pictures)
            yield "items", name, names.get(name, name), compact(model), None, False


def entities(names, have):
    import entity_art
    from entity_model_export import project

    base = entity_art.baseline()
    for folder, kind in entity_art.FOLDERS.items():
        for name in base.models[folder]:
            if (kind, name) not in have:
                yield kind, name, names.get(name, name), compact(project(base, folder, name)), None, False


def textures(names, have):
    import texture_art
    import texture_model

    carried = texture_model.carried()
    for pack in texture_art.PACKS:
        files = texture_model.shipped(pack)
        for key in texture_model.select("", sorted(files)):
            full = f"{pack}/{key}"
            if pack == "default" and texture_model.owned_elsewhere(key, carried) or ("textures", full) in have:
                continue
            leaf = key.rsplit("/", 1)[-1]
            title = names.get(leaf.removesuffix("_m"), leaf)
            yield "textures", full, title, compact(texture_model.project(leaf, files[key])), None, False


SCRIPTED = (rigs, blocks, buildings, held, entities, textures)


def entries():
    names = chinese()
    have = set()
    for entry in [*originals(names), *painted(names)]:
        have.add(entry[:2])
        yield entry
    for source in SCRIPTED:
        yield from source(names, have)
