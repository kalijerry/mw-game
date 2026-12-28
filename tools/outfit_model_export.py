"""衣橱衣物 → 建模软件工程文件。人体骨骼和附加关节都是组，组的轴点就是转轴。

只有一帧的关节直接转在组上；多帧的做成旋转动画，同样长度的放在一段里。弹簧写在组名里
（`[spring 频率 阻尼 限角]`），末端是组里名叫 `[tip]` 的小方块。基础外观的部件锁住作参照。"""
import base64
import io
import uuid

from entity_model_export import FACES, _size

TIP = 0.4  # 末端小方块的边长（软件单位）


def project(key, entry, bones, body, pictures, slots):
    count = [0]

    def uid():
        count[0] += 1
        return str(uuid.uuid5(uuid.NAMESPACE_OID, f"outfit/{key}/{count[0]}"))

    elements, held, groups, animations = [], {}, [], {}

    def cube(name, parent, lo, hi, texture, faces=None, glow=False, uv=None, base=False):
        rect = [v * 16 for v in (uv or (0, 0, 1, 1))]
        sides = {f: {"uv": rect, "texture": slots.index((faces or {}).get(side, texture))} for f, side in FACES.items()}
        marks = [m for m, on in (("[glow]", glow), ("[base]", base)) if on]
        if uv:
            marks.append("[uv %s]" % " ".join(f"{v!r}" for v in uv))
        element = {"uuid": uid(), "name": " ".join([name, *marks]), "type": "cube", "box_uv": False,
                   "from": lo, "to": hi, "rotation": [0, 0, 0], "faces": sides,
                   "origin": [(a + b) / 2 for a, b in zip(lo, hi)]}
        if base:
            element["locked"] = True
        elements.append(element)
        held.setdefault(parent, []).append(element["uuid"])

    for parts, borrowed in (([] if entry.get("replace") else body, True), (entry["parts"], False)):
        for p in parts:
            cube(p["name"], p["parent"], _size(p["from"]), _size(p["to"]), p.get("texture"), p.get("faces"),
                 p.get("glow", False), p.get("uv"), borrowed)
    joints = entry.get("joints", [])
    for j in joints:
        if "spring" in j:
            tip = _size(j["spring"]["tip"])
            cube("[tip]", j["name"], [v - TIP / 2 for v in tip], [v + TIP / 2 for v in tip], slots[0])

    nodes = {}
    for name, parent, pivot, joint in [(n, b["parent"], b["pivot"], None) for n, b in bones.items()] + [
            (j["name"], j["parent"], j["pivot"], j) for j in joints]:
        node, label, turn = uid(), name, [0, 0, 0]
        keys = (joint or {}).get("keys", [])
        if joint and "spring" in joint:
            s = joint["spring"]
            label += f" [spring {s['frequency']!r} {s['damping']!r} {s['limit']!r}]"
        if len(keys) == 1:
            turn = keys[0][1:]
        elif keys:
            period = keys[-1][0]
            animation = animations.setdefault(period, {"uuid": uid(), "name": f"cycle_{period:.4g}s", "loop": "loop",
                                                       "length": period, "snapping": 100, "animators": {}})
            animation["animators"][node] = {"name": name, "type": "bone", "keyframes": [
                {"channel": "rotation", "time": k[0], "uuid": uid(), "interpolation": "linear",
                 "data_points": [{"x": k[1], "y": k[2], "z": k[3]}]} for k in keys]}
        groups.append({"uuid": node, "name": label, "origin": _size(pivot), "rotation": turn})
        nodes[name] = (parent, {"uuid": node, "isOpen": False, "children": held.get(name, [])})
    outliner = []
    for parent, node in nodes.values():
        (nodes[parent][1]["children"] if parent else outliner).append(node)

    textures = []
    for n, slot in enumerate(slots):
        buffer = io.BytesIO()
        pictures[slot].save(buffer, "PNG")
        textures.append({"uuid": uid(), "id": str(n), "name": slot + ".png", "width": 16, "height": 16,
                         "uv_width": 16, "uv_height": 16,
                         "source": "data:image/png;base64," + base64.b64encode(buffer.getvalue()).decode()})
    return {"meta": {"format_version": "5.0", "model_format": "free", "box_uv": False}, "name": key,
            "resolution": {"width": 16, "height": 16}, "elements": elements, "groups": groups,
            "outliner": outliner, "textures": textures, "animations": list(animations.values())}
