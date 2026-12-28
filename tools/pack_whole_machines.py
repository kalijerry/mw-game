"""从整件设备的唯一主题清单提取资源包使用的方块键，沿用游戏登记顺序。"""

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "crates"
SOURCE = ROOT / "mw-content/src"


def topic_names(text):
    """读取 lib.rs 的主题宏。遇到清单缺失、不能识别的行或重复主题时拒绝漏装。"""
    blocks = re.findall(r"^whole_machine_topics!\s*\{([^}]*)\}", text, re.M)
    if len(blocks) != 1:
        raise ValueError("lib.rs 应有且只有一份整件设备主题清单")
    names = []
    for line in blocks[0].splitlines():
        item = line.partition("//")[0].strip()
        if not item:
            continue
        if not re.fullmatch(r"[a-z_]\w*_items,", item):
            raise ValueError(f"整件设备主题应一行一个：{line}")
        name = item[:-1]
        if name in names:
            raise ValueError(f"整件设备主题重复：{name}")
        names.append(name)
    if not names:
        raise ValueError("整件设备主题清单为空")
    return names


def whole_machines():
    """方块键不带 base:。压板线部件从它的共用表取键。"""
    listed = (SOURCE / "lib.rs").read_text(encoding="utf-8")
    line = (ROOT / "mw-machine/src/press_line.rs").read_text(encoding="utf-8")
    parts = re.findall(r'"(\w+)"', re.search(r"PART_KEYS[^=]*= \[(.*?)\];", line, re.S).group(1))
    keys = {}
    for topic in topic_names(listed):
        text = (SOURCE / f"{topic}.rs").read_text(encoding="utf-8")
        table = re.search(r": \[Entry; (\d+)\] = \[(.*?)\];", text, re.S)
        if not table:
            raise ValueError(f"{topic}.rs 缺少设备表")
        found = [parts[int(n)] if n else key for key, n in re.findall(r'\(\s*(?:"(\w+)"|PART_KEYS\[(\d+)\]),\s*"', table.group(2))]
        if len(found) != int(table.group(1)):
            raise ValueError(f"{topic}.rs: read {len(found)} of {table.group(1)} machines")
        for key in found:
            if key in keys:
                raise ValueError(f"整件设备键 {key} 重复：{keys[key]} 与 {topic}")
            keys[key] = topic
    return list(keys)
