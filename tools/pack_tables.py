"""读材质包的方块表和图标表：主表加按条目分的小文件（`blocks/`、`models/icons/`）。

和 `crates/mw-pack-index` 同一套规则。读默认包或任意材质包都走这里，不要直接读主表。
"""

import json
from pathlib import Path


def _parts(pack, folder):
    for path in sorted((Path(pack) / folder).glob("*.json")):
        yield path, json.loads(path.read_text(encoding="utf-8"))


def _main(pack, name, empty):
    path = Path(pack) / name
    if not path.is_file() and (Path(pack) / name.removesuffix(".json")).is_dir():
        return empty
    return json.loads(path.read_text(encoding="utf-8"))


def read_blocks(pack):
    """{键: 外观}。同一个键登记两次就报错。"""
    table = _main(pack, "blocks.json", {"blocks": {}})["blocks"]
    for path, part in _parts(pack, "blocks"):
        for key, look in part.items():
            if key in table:
                raise ValueError(f"{path}：{key} 重复登记")
            table[key] = look
    return table


def read_icons(pack):
    """[{"key", "texture"}]，有小文件时按键排序。"""
    icons = _main(pack, "models/icons.json", {"icons": []})["icons"]
    extra = []
    for path, part in _parts(pack, "models/icons"):
        if any(i["key"] == part["key"] for i in (*icons, *extra)):
            raise ValueError(f"{path}：{part['key']} 重复登记")
        extra.append(part)
    return sorted([*icons, *extra], key=lambda i: i["key"]) if extra else icons


# 默认包里已经进了主表的键以仓库里的主表为准：主表只减不增，新键各写一个小文件。
COMMITTED = Path(__file__).resolve().parent.parent / "assets/packs/default"


def _write(path, data, sort_keys=False):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False, sort_keys=sort_keys) + "\n", encoding="utf-8", newline="\n")


PINS = Path(__file__).resolve().parent / "pack_pins.txt"


def _split(out, folder, entries, kept):
    """`entries` 是 {键: 小文件内容}；主表没有的键各写一份。

    仓库里有、生成表里没有的小文件是手工登记的，原样保留（要删就删仓库里的那个文件）。
    生成表里也有、但手工改过的，在 `pack_pins.txt` 里记一行，同样以仓库里的为准。"""
    # 冒号在部分系统上不能做文件名（朝向变体的键带冒号）。
    def stem(key):
        return key.removeprefix("base:").replace(":", ".")

    # 手工写的小文件可以一份登记好几个键（文件名不是键名），这些键不再另写。
    grouped = set()
    for p in (COMMITTED / folder).glob("*.json"):
        part = json.loads(p.read_text(encoding="utf-8"))
        grouped |= {k for k in ([part["key"]] if "key" in part else part) if stem(k) != p.stem}

    pinned = {line for line in PINS.read_text(encoding="utf-8").splitlines() if line.startswith(folder + "/")}
    wanted = {stem(key): body for key, body in entries.items()
              if key not in kept | grouped and f"{folder}/{stem(key)}.json" not in pinned}
    taken = wanted.keys() | {stem(key) for key in kept}
    hand = {p.name: p.read_bytes() for p in (COMMITTED / folder).glob("*.json") if p.stem not in taken}
    for old in (Path(out) / folder).glob("*.json"):
        if old.stem not in wanted and old.name not in hand:
            old.unlink()
    for name, body in wanted.items():
        _write(Path(out) / folder / (name + ".json"), body, sort_keys=True)
    for name, data in hand.items():
        target = Path(out) / folder / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)


def write_blocks(out, table):
    """写默认包的方块表。"""
    kept = set(json.loads((COMMITTED / "blocks.json").read_text(encoding="utf-8"))["blocks"])
    _split(out, "blocks", {k: {k: v} for k, v in table.items()}, kept)
    _write(Path(out) / "blocks.json", {"blocks": {k: v for k, v in table.items() if k in kept}},
           sort_keys=True)


def write_icon_table(out, size, icons):
    """写默认包的图标表。"""
    main = json.loads((COMMITTED / "models/icons.json").read_text(encoding="utf-8"))
    kept = {i["key"] for i in main["icons"]}
    _split(out, "models/icons", {i["key"]: i for i in icons}, kept)
    _write(Path(out) / "models/icons.json",
           {"format": 1, "cell": size, "icons": [i for i in icons if i["key"] in kept]})
