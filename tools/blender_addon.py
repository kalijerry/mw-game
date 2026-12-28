#!/usr/bin/env python3
"""把 Blender 插件打成可安装的压缩包。只用标准库。

    python3 -B tools/blender_addon.py [输出目录]   # 默认当前目录

装法和用法见 `tools/blender/README.md`。"""
import sys
import zipfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
PACKAGE = "mw_bbmodel"
# 机器造型的检查器一起带上，导出时能当场告诉画师哪里进不了游戏。
RULES = ("rig_model_import.py", "rig_model_prism.py", "rig_skin.py", "gen_bodies_extent.py")


def build(folder):
    out = Path(folder) / "mw_bbmodel_addon.zip"
    out.parent.mkdir(parents=True, exist_ok=True)
    files = {f"{PACKAGE}/{p.name}": p for p in sorted((TOOLS / "blender" / PACKAGE).glob("*.py"))}
    files.update({f"{PACKAGE}/game/{name}": TOOLS / name for name in RULES})
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, path in files.items():
            archive.write(path, name)
    return out


if __name__ == "__main__":
    if len(sys.argv) > 2:
        sys.exit(__doc__)
    print(build(sys.argv[1] if len(sys.argv) > 1 else "."))
