#!/usr/bin/env python3
"""生物和人物造型与建模软件工程文件互转（要 Pillow）。

    python3 -B tools/entity_model.py export <名字>… [--to 目录]   # 默认 art/creatures/、art/players/
    python3 -B tools/entity_model.py check <文件.bbmodel>…        # 能不能进游戏

改好的文件放在 `art/` 下，再跑 `gen_default_pack.py`。约定见 `art/README.md`。"""
import json
import sys
from pathlib import Path

from entity_art import ART, FOLDERS, baseline, read
from entity_model_export import project
from rig_model_import import ModelError


def export(name, folder=None):
    base = baseline()
    kind = next((k for k in FOLDERS if name in base.models[k]), None)
    if not kind:
        near = sorted(n for k in FOLDERS for n in base.models[k] if name in n)
        sys.exit(f"没有生物或人物 {name}" + (f"，相近的有：{' '.join(near)}" if near else ""))
    path = (folder or ART / FOLDERS[kind]) / f"{name}.bbmodel"
    if path.exists():
        sys.exit(f"{path} 已经在了，不覆盖；要重新导出请先删掉它")
    path.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(project(base, kind, name), separators=(",", ":"))
    path.write_text(text + "\n", "utf-8")
    print(path)


def main(args):
    folder = None
    if "--to" in args:
        at = args.index("--to")
        folder, args = Path(args[at + 1]), args[:at] + args[at + 2:]
    if len(args) > 1 and args[0] == "export":
        for name in args[1:]:
            export(name, folder)
    elif len(args) > 1 and args[0] == "check":
        base = baseline()
        for path in map(Path, args[1:]):
            try:
                _, entry, painted = read(base, path)
            except ModelError as error:
                sys.exit(str(error))
            print(f"{path.name}：可以进游戏，{len(entry['parts'])} 个部件，改过的贴图 {len(painted)} 张")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
