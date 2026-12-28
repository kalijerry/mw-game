"""生物、人物造型 → 建模软件工程文件（`.bbmodel`，通用模型 5.0）。

工程文件里 16 单位是 1 格，游戏部件表里 40 单位是 1 格。骨骼是同名的组，组的轴点就是关节；
贴图按槽命名（`coat.png`）。脚、原点、朝向两边一样：正面朝北。"""
import base64
import io
import uuid

from entity_art import CREATURE_SLOTS, PLAYER_SLOTS, tile_names, whole

SCALE = 16 / 40
FACES = {"north": "front", "south": "back", "east": "right", "west": "left", "up": "top", "down": "bottom"}


def _size(values):
    return [round(v * SCALE, 6) for v in values]


def project(base, kind, key):
    count = [0]

    def uid():
        count[0] += 1
        return str(uuid.uuid5(uuid.NAMESPACE_OID, f"{kind}/{key}/{count[0]}"))

    slots = PLAYER_SLOTS if kind == "players" else CREATURE_SLOTS
    bones, inherited = whole(base, kind, key)
    elements, held = [], {}
    for part, borrowed in [(p, True) for p in inherited] + [(p, False) for p in base.models[kind][key]["parts"]]:
        faces = {}
        for face, side in FACES.items():
            slot = part.get("faces", {}).get(side, part.get("texture"))
            uv = [v * 16 for v in part.get("uv", (0, 0, 1, 1))]
            faces[face] = {"uv": uv, "texture": slots.index(slot)}
        marks = [m for m, on in (("[glow]", part.get("glow")), ("[pivot]", "pivot" in part), ("[base]", borrowed)) if on]
        if "uv" in part:
            marks.append("[uv %s]" % " ".join(f"{v!r}" for v in part["uv"]))
        lo, hi = _size(part["from"]), _size(part["to"])
        element = {"uuid": uid(), "name": " ".join([part["name"], *marks]), "type": "cube", "box_uv": False,
                   "from": lo, "to": hi, "rotation": [0, 0, 0], "faces": faces,
                   "origin": _size(part["pivot"]) if "pivot" in part else [(a + b) / 2 for a, b in zip(lo, hi)]}
        if borrowed:
            element["locked"] = True
        elements.append(element)
        held.setdefault(part["parent"], []).append(element["uuid"])

    groups = []

    def bone(name):
        node = uid()
        groups.append({"uuid": node, "name": name, "origin": _size(bones[name]["pivot"]), "rotation": [0, 0, 0]})
        children = held.get(name, []) + [bone(n) for n, b in bones.items() if b["parent"] == name]
        return {"uuid": node, "isOpen": False, "children": children}

    outliner = [bone(n) for n, b in bones.items() if b["parent"] is None]
    names, textures = tile_names(base, kind, key), []
    for n, slot in enumerate(slots):
        buffer = io.BytesIO()
        base.tiles[names[slot]].save(buffer, "PNG")
        source = "data:image/png;base64," + base64.b64encode(buffer.getvalue()).decode()
        textures.append({"uuid": uid(), "id": str(n), "name": slot + ".png", "width": 16, "height": 16,
                         "uv_width": 16, "uv_height": 16, "source": source})
    return {"meta": {"format_version": "5.0", "model_format": "free", "box_uv": False}, "name": key,
            "resolution": {"width": 16, "height": 16}, "elements": elements, "groups": groups,
            "outliner": outliner, "textures": textures}
