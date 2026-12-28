"""建模软件工程文件 → 生物、人物的部件表条目。只用标准库。"""
import base64
import re

from rig_model_import import ModelError, tags, tidy

FACES = {"north": "front", "south": "back", "east": "right", "west": "left", "up": "top", "down": "bottom"}


def _game(values):
    return [tidy(v * 40 / 16) for v in values]


def part_of(element, bone, names, slots):
    """一个长方体 → 一个部件。`names` 是文件里贴图的槽名。"""
    label = element.get("name") or element["uuid"]
    name = re.sub(r"\s*\[[^\]]+\]", "", element.get("name") or "").strip()
    if not name:
        raise ModelError(f"{label}：部件要有名字")
    if element.get("type", "cube") != "cube":
        raise ModelError(f"{label}：生物和人物只能用长方体拼")
    if any(abs(r) > 1e-4 for r in element.get("rotation", ())):
        raise ModelError(f"{label}：部件不能转角度（动作由游戏给）")
    if any(abs(s - 1) > 1e-4 for s in element.get("stretch", ())):
        raise ModelError(f"{label}：不支持拉伸（stretch），请直接改尺寸")
    grow = element.get("inflate", 0)
    lo = [min(a, b) - grow for a, b in zip(element["from"], element["to"])]
    hi = [max(a, b) + grow for a, b in zip(element["from"], element["to"])]
    if any(h - l < 1e-4 for l, h in zip(lo, hi)):
        raise ModelError(f"{label}：厚度是零，游戏画不了纸片")
    faces = {}
    for face, side in FACES.items():
        index = element.get("faces", {}).get(face, {}).get("texture")
        if index is None or index is False:
            raise ModelError(f"{label}：{face} 面没有贴材质，六个面都要贴")
        if names[index] not in slots:
            raise ModelError(f"{label}：贴图名只能是 {' '.join(slots)}，现在是 {names[index]}")
        faces[side] = names[index]
    used = list(faces.values())
    every = max(dict.fromkeys(used), key=used.count)
    out = {"name": name, "parent": bone, "from": _game(lo), "to": _game(hi), "texture": every}
    if other := {side: slot for side, slot in faces.items() if slot != every}:
        out["faces"] = other
    marks = tags(element.get("name"))
    if "glow" in marks:
        out["glow"] = True
    if "pivot" in marks:
        out["pivot"] = _game(element.get("origin", (0, 0, 0)))
    if "uv" in marks:
        out["uv"] = [tidy(v) for v in marks["uv"].split()]
    return out


def entry_of(model, slots, bones):
    """(骨骼, 部件, {槽: PNG 字节})。`bones` 是原来的骨骼表，组只能用里面的名字当骨骼。"""
    if float(model.get("meta", {}).get("format_version", "0")) < 5:
        raise ModelError("工程文件格式太旧，请用 5.0 以上的版本打开后另存一次")
    textures = model.get("textures", [])
    names = [re.sub(r"\.png$", "", t["name"]) for t in textures]
    groups = {g["uuid"]: g for g in model.get("groups", [])}
    found, owner = {}, {}

    def walk(nodes, bone):
        for node in nodes:
            if isinstance(node, str):
                owner[node] = bone
                continue
            group = {**node, **groups.get(node["uuid"], {})}
            if group.get("export") is False:
                continue
            name = re.sub(r"\s*\[[^\]]+\]", "", group.get("name") or "").strip()
            if any(abs(r) > 1e-4 for r in group.get("rotation", ())):
                raise ModelError(f"{name}：组不能转角度")
            inner = bone
            if name in bones:
                if name in found:
                    raise ModelError(f"有两个叫 {name} 的骨骼组")
                found[name] = {"parent": bone, "pivot": _game(group.get("origin", (0, 0, 0)))}
                inner = name
            walk(node.get("children", []), inner)

    walk(model.get("outliner", []), None)
    parts = []
    for element in model.get("elements", []):
        if element["uuid"] not in owner or element.get("export") is False or "base" in tags(element.get("name")):
            continue
        if element.get("type", "cube") not in ("cube", "mesh"):
            continue  # 定位点之类只给编辑器用
        if owner[element["uuid"]] is None:
            raise ModelError(f"{element.get('name')}：部件要放在骨骼组里（{' '.join(bones)}）")
        parts.append(part_of(element, owner[element["uuid"]], names, slots))
    if not parts:
        raise ModelError("一个部件都没有")
    pictures = {}
    for slot, texture in zip(names, textures):
        source = texture.get("source") or ""
        if slot in slots and source.startswith("data:image/png;base64,"):
            pictures[slot] = base64.b64decode(source.split(",", 1)[1])
    return {**bones, **found}, parts, pictures
