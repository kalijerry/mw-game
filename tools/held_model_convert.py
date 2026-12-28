"""手持器具造型（`client/src/voxel/held/gear/models/*.json`）和建模软件工程文件互转。只用标准库。

单位、坐标、角度两边一样（1/16 格，Z·Y·X）。组就是 `bones`，长方体就是 `boxes`，
名字带 `[tip]` 这类标记的小方块是定位点，名叫 `draw` 的动画是拉弓时转多少。"""
import math
import uuid

from rig_model_import import ModelError, tags, tidy

TEXTURES = ("wood", "wrap", "cord", "head", "feather")
POINTS = ("tip", "nock", "bolt", "off_hand")
FACES = ("east", "west", "up", "down", "south", "north")  # 游戏的六面次序
MARK = 0.4  # 定位点小方块的边长
HEAD_PREVIEW = {"bow": "flint"}  # 预览用哪一档材质，其余用铁


def rounded(values):
    return [tidy(v, 5) for v in values]


def turned(point, deg):
    """绕原点按 Z·Y·X 转（先绕 X，再 Y，再 Z）。"""
    p = list(point)
    for axis in range(3):
        a, b = (axis + 1) % 3, (axis + 2) % 3
        c, s = math.cos(math.radians(deg[axis])), math.sin(math.radians(deg[axis]))
        p[a], p[b] = p[a] * c - p[b] * s, p[a] * s + p[b] * c
    return p


def export(name, model, images=None):
    """工程文件内容；`images` 是贴图名到 `data:` 地址，只为了在软件里看着像。"""
    count = [0]

    def uid():
        count[0] += 1
        return str(uuid.uuid5(uuid.NAMESPACE_OID, f"held/{name}/{count[0]}"))

    textures, elements, groups = [], [], []

    def texture(tex):
        full = f"held_{tex}" if tex != "head" else f"held_head_{HEAD_PREVIEW.get(name, 'iron')}"
        if full not in textures:
            textures.append(full)
        return textures.index(full)

    def cube(label, centre, size, turn, faces):
        elements.append({
            "uuid": uid(), "name": label, "type": "cube", "box_uv": False,
            "from": rounded(c - s / 2 for c, s in zip(centre, size)),
            "to": rounded(c + s / 2 for c, s in zip(centre, size)),
            "origin": centre, "rotation": turn, "faces": faces})
        return elements[-1]["uuid"]

    bones = model["bones"]
    ids = [uid() for _ in bones]
    nodes = [{"uuid": i, "isOpen": True, "children": []} for i in ids]
    outliner = []
    for n, bone in enumerate(bones):
        groups.append({"uuid": ids[n], "name": bone["name"], "origin": bone["pivot"], "rotation": bone.get("turn", [0, 0, 0])})
        (nodes[bone["parent"]]["children"] if "parent" in bone else outliner).append(nodes[n])

    def place(item, child):
        (nodes[item["bone"]]["children"] if "bone" in item else outliner).append(child)

    for box in model["boxes"]:
        tex = box["tex"] if isinstance(box["tex"], list) else [box["tex"]] * 6
        faces = {}
        for k, face in enumerate(FACES):
            axis = k // 2
            span = [min(max(box["size"][a] / 8, 1 / 16), 1) * 16 for a in ((2, 1), (0, 2), (0, 1))[axis]]
            faces[face] = {"uv": [0, 0, *rounded(span)], "texture": texture(tex[k])}
        place(box, cube("box", box["at"], box["size"], box.get("turn", [0, 0, 0]), faces))
    for point in model["points"]:
        blank = {f: {"uv": [0, 0, 1, 1], "texture": None} for f in FACES}
        place(point, cube(f"point [{point['name']}]", point["at"], [MARK] * 3, [0, 0, 0], blank))

    animators = {}
    for n, bone in enumerate(bones):
        if "draw" in bone:
            keys = [{"channel": "rotation", "time": t, "uuid": uid(), "interpolation": "linear",
                     "data_points": [dict(zip("xyz", v))]} for t, v in ((0, [0, 0, 0]), (1, bone["draw"]))]
            animators[ids[n]] = {"name": bone["name"], "type": "bone", "keyframes": keys}
    animations = [{"uuid": uid(), "name": "draw", "loop": "hold", "length": 1, "snapping": 100, "animators": animators}] if animators else []
    return {
        "meta": {"format_version": "5.0", "model_format": "free", "box_uv": False},
        "name": name, "resolution": {"width": 16, "height": 16},
        "elements": elements, "groups": groups, "outliner": outliner, "animations": animations,
        "textures": [{"uuid": uid(), "id": str(i), "name": t + ".png", "width": 16, "height": 16,
                      "uv_width": 16, "uv_height": 16, "source": (images or {}).get(t, "")}
                     for i, t in enumerate(textures)],
    }


def material(name):
    short = name.removesuffix(".png").removeprefix("held_")
    short = "head" if short.startswith("head_") else short
    if short not in TEXTURES:
        raise ModelError(f"手持物品只能用 held_wood、held_wrap、held_cord、held_head_*、held_feather 这几种贴图，不能用 {name}")
    return short


def box_of(element, textures):
    who = element.get("name") or element["uuid"]
    if element.get("type", "cube") != "cube":
        raise ModelError(f"{who}：手持物品只能用长方体")
    if any(abs(s - 1) > 1e-4 for s in element.get("stretch", ())):
        raise ModelError(f"{who}：不支持拉伸（stretch），请直接改尺寸")
    grow = element.get("inflate", 0)
    lo = [min(a, b) - grow for a, b in zip(element["from"], element["to"])]
    hi = [max(a, b) + grow for a, b in zip(element["from"], element["to"])]
    centre = [(a + b) / 2 for a, b in zip(lo, hi)]
    turn = element.get("rotation") or [0, 0, 0]
    origin = element.get("origin") or [0, 0, 0]
    # 游戏绕盒子中心转；支点在别处时把中心挪过去。
    at = [o + r for o, r in zip(origin, turned([c - o for c, o in zip(centre, origin)], turn))]
    size = [h - l for l, h in zip(lo, hi)]
    marks = [p for p in POINTS if p in tags(element.get("name"))]
    if marks:
        return "points", {"name": marks[0], "at": rounded(at)}
    if min(size) < 1e-4:
        raise ModelError(f"{who}：厚度是零，游戏画不了纸片")
    names = []
    for face in FACES:
        index = element.get("faces", {}).get(face, {}).get("texture")
        names.append(None if index is None or index is False else material(textures[index]))
    used = [n for n in names if n]
    if not used:
        raise ModelError(f"{who}：没有贴材质")
    every = max(dict.fromkeys(used), key=used.count)
    tex = [n or every for n in names]
    out = {"at": rounded(at), "size": rounded(size), "tex": every if tex == [every] * 6 else tex}
    if any(abs(r) > 1e-4 for r in turn):
        out["turn"] = rounded(turn)
    return "boxes", out


def draws(model):
    """每个组拉满时多转的角度。"""
    animations = model.get("animations", [])
    if len(animations) > 1 or (animations and animations[0].get("name") != "draw"):
        raise ModelError("手持物品只认一段名叫 draw 的动画（时间 0 是松手，末尾是拉满）")
    out = {}
    for animation in animations:
        for group, animator in animation.get("animators", {}).items():
            frames = sorted(animator.get("keyframes", []), key=lambda k: k["time"])
            if not frames:
                continue
            ends = [frames[0]["time"], frames[-1]["time"]]
            if len(frames) != 2 or any(f["channel"] != "rotation" or f.get("interpolation", "linear") != "linear" for f in frames) \
                    or abs(ends[0]) > 1e-3 or abs(ends[1] - float(animation["length"])) > 1e-3:
                raise ModelError("draw 动画每个组只能有首尾两个线性的旋转关键帧")
            try:
                first, last = ([float(f["data_points"][0].get(a) or 0) for a in "xyz"] for f in frames)
            except (TypeError, ValueError):
                raise ModelError("关键帧只能填数字，不能填表达式") from None
            if any(abs(v) > 1e-4 for v in first):
                raise ModelError("draw 动画第一帧要是 0（松手的样子直接摆在模型里）")
            out[group] = rounded(last)
    return out


def load(project):
    """工程文件 → 游戏读的造型数据。"""
    if float(project.get("meta", {}).get("format_version", "0")) < 5:
        raise ModelError("工程文件格式太旧，请用 5.0 以上的版本打开后另存一次")
    textures = [t["name"] for t in project.get("textures", [])]
    elements = {e["uuid"]: e for e in project.get("elements", [])}
    groups = {g["uuid"]: g for g in project.get("groups", [])}
    moving = draws(project)
    out = {"bones": [], "boxes": [], "points": []}

    def walk(nodes, holder):
        inside = {} if holder is None else {"bone": holder}
        for node in nodes:
            if isinstance(node, str):
                element = elements.get(node)
                if element and element.get("export") is not False and element.get("type", "cube") != "locator":
                    kind, item = box_of(element, textures)
                    out[kind].append({**item, **inside})
                continue
            group = {**node, **groups.get(node["uuid"], {})}
            if group.get("export") is False:
                continue
            bone = {"name": group.get("name") or "group", "pivot": rounded(group.get("origin") or [0, 0, 0])}
            if any(abs(r) > 1e-4 for r in group.get("rotation") or ()):
                bone["turn"] = rounded(group["rotation"])
            if node["uuid"] in moving:
                bone["draw"] = moving[node["uuid"]]
            if holder is not None:
                bone["parent"] = holder
            out["bones"].append(bone)
            walk(node.get("children", []), len(out["bones"]) - 1)

    walk(project.get("outliner", []), None)
    if not out["boxes"]:
        raise ModelError("文件里没有部件")
    return out
