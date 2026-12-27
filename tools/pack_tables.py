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
