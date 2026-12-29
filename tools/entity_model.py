#!/usr/bin/env python3
"""生物、人物造型和衣橱衣物与建模软件工程文件互转（要 Pillow）。

    python3 -B tools/entity_model.py export <名字>… [--to 目录]   # 默认 art/creatures/、art/players/
    python3 -B tools/entity_model.py check <文件.bbmodel>…        # 能不能进游戏

改好的文件放在 `art/` 下，再跑 `gen_default_pack.py`。约定见 `art/README.md`。"""
import json
import sys
from pathlib import Path

from player_pack_check import check_pack
from rig_model_import import ModelError


def export(name, folder=None):
    from entity_art import ART, FOLDERS, PLAYER_SLOTS, baseline
    from entity_model_export import project
    import outfit_art
    import outfit_model_export

    base, outfits = baseline(), outfit_art.wardrobe()
    kind = next((k for k in FOLDERS if name in base.models[k]), None)
    if not kind and name not in outfits:
        near = sorted(n for names in (*base.models.values(), outfits) for n in names if name in n)
        sys.exit(f"没有生物、人物或衣物 {name}" + (f"，相近的有：{' '.join(near)}" if near else ""))
    path = (folder or ART / FOLDERS[kind or "players"]) / f"{name}.bbmodel"
    if path.exists():
        sys.exit(f"{path} 已经在了，不覆盖；要重新导出请先删掉它")
    path.parent.mkdir(parents=True, exist_ok=True)
    if kind:
        model = project(base, kind, name)
    else:
        entry = outfits[name]
        bones, body, pictures = outfit_art.style_look(base, entry["style"])
        model = outfit_model_export.project(name, entry, bones, body, pictures, PLAYER_SLOTS)
        note = {k: entry[k] for k in ("name", "style", "replace") if k in entry}
        path.with_suffix(".json").write_text(json.dumps(note, ensure_ascii=False) + "\n", "utf-8")
    path.write_text(json.dumps(model, separators=(",", ":")) + "\n", "utf-8")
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
        base = None
        for path in map(Path, args[1:]):
            try:
                if path.suffix.lower() == ".zip":
                    info = check_pack(path)
                    print(
                        f"{path.name}：可以导入，{info['parts']} 个部件，{info['joints']} 个关节，"
                        f"贴图 {info['textures']} 张（{info['name']} / {info['author']}）"
                    )
                    continue
                from entity_art import baseline, read
                import outfit_art

                if base is None:
                    base = baseline()
                if outfit_art.is_outfit(base, path):
                    _, entry, warnings = outfit_art.read(base, path)
                    said = [f"{len(entry.get('joints', []))} 个关节", *warnings]
                else:
                    _, entry, painted = read(base, path)
                    said = [f"改过的贴图 {len(painted)} 张"]
            except ModelError as error:
                sys.exit(str(error))
            print(f"{path.name}：可以进游戏，{len(entry['parts'])} 个部件，" + "；".join(said))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
