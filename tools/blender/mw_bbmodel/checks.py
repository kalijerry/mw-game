"""导出时给画师的提示：游戏读不了什么。文件照样写出来，什么都不丢。"""
import sys
from pathlib import Path


def rig_rules():
    """机器造型的检查器：装好的插件里带一份，在仓库里直接用 tools/ 下的。"""
    here = Path(__file__).resolve().parent
    for folder in (here / "game", here.parent.parent):
        if (folder / "rig_model_import.py").exists():
            if str(folder) not in sys.path:
                sys.path.append(str(folder))
            import rig_model_import

            return rig_model_import
    return None


def is_rig(doc, path):
    folders = set(Path(path).parts[-3:-1])
    if folders & {"machines", "ships"}:
        return True
    if folders & {"blocks", "buildings", "creatures", "players", "items"}:
        return False
    names = [t["name"] for t in doc.get("textures", [])]
    return bool(names) and all(n.startswith("rig_") and "@" not in n for n in names)


def game(doc, path):
    rules = rig_rules()
    if rules is None or not is_rig(doc, path):
        return []
    notes = []
    textures = [t["name"].removesuffix(".png") for t in doc.get("textures", [])]
    for element in doc.get("elements", []):
        try:
            rules.solid(element, textures)
        except (rules.ModelError, KeyError, IndexError) as error:
            notes.append(str(error))
        if len(notes) >= 10:
            break
    if not notes:
        try:
            rules.rig_groups(doc)
        except (rules.ModelError, KeyError, IndexError) as error:
            notes.append(str(error))
    return [f"进不了游戏：{n}" for n in notes]
