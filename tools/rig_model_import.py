"""建模软件工程文件（`.bbmodel`，通用模型、5.0 起的格式）→ 机器造型。只用标准库。

单位一样（1 格 = 16），坐标原点就是占地的西、下、北角，北是 -Z。
长方体方块转成 `box`，正棱柱网格转成 `drum`；组和动画转成动作，写在名字里的标记见 `art/README.md`。"""
import math
import re

from rig_model_prism import prism
from rig_skin import cube_faces, is_sheet, mesh_faces

FACES = ("north", "south", "east", "west", "up", "down")
USES = ("climb", "trim")
LOOKS = ("run", "idle", "fault")


class ModelError(ValueError):
    pass


def tidy(v, digits=4):
    v = round(float(v), digits)
    return int(v) if v == int(v) else v


def tags(name):
    """名字里方括号的标记：`冲头 [run] [phase 0.5]` → {"run": "", "phase": "0.5"}。"""
    return {(parts := t.split(None, 1))[0]: parts[1] if len(parts) > 1 else "" for t in re.findall(r"\[([^\]]+)\]", name or "")}


def single_turn(rotation, pivot, who):
    used = [(k, r) for k, r in enumerate(rotation or (0, 0, 0)) if abs(r) > 1e-4]
    if len(used) > 1:
        raise ModelError(f"{who}：一个部件只能绕一根轴转角度")
    return {"axis": "xyz"[used[0][0]], "deg": tidy(used[0][1]), "pivot": [tidy(p) for p in pivot]} if used else None


def face_names(element, textures):
    """每个面的贴图名；没贴的面是 None。"""
    out = {}
    for key, face in element.get("faces", {}).items():
        index = face.get("texture")
        out[key] = None if index is None or index is False else textures[index]
    return out


def common(names, who):
    used = [n for n in names if n]
    if not used:
        raise ModelError(f"{who}：没有贴材质")
    return max(dict.fromkeys(used), key=used.count)


def cube(element, textures, who):
    grow = element.get("inflate", 0)
    if any(abs(s - 1) > 1e-4 for s in element.get("stretch", ())):
        raise ModelError(f"{who}：不支持拉伸（stretch），请直接改尺寸")
    lo = [min(a, b) - grow for a, b in zip(element["from"], element["to"])]
    hi = [max(a, b) + grow for a, b in zip(element["from"], element["to"])]
    if any(h - l < 1e-4 for l, h in zip(lo, hi)):
        raise ModelError(f"{who}：厚度是零，游戏画不了纸片")
    names = face_names(element, textures)
    every = common(names.values(), who)
    tex = {"all": every, **{f: names[f] for f in FACES if names.get(f) and names[f] != every}}
    out = {"box": [tidy(v) for v in lo + hi], "tex": tex}
    turn = single_turn(element.get("rotation"), element.get("origin", (0, 0, 0)), who)
    return {**out, "turn": turn} if turn else out


def solid(element, textures):
    who = element.get("name") or element["uuid"]
    kind = element.get("type", "cube")
    if kind == "cube":
        out = cube(element, textures, who)
    elif kind == "mesh":
        out = prism(element, face_names(element, textures), who)
    else:
        return None  # 定位点之类只给编辑器用
    if any(map(is_sheet, face_names(element, textures).values())):  # 手画的展开图：照 UV 画
        out["faces"] = cube_faces(element) if kind == "cube" else wrapped(element, out["drum"])
    marks = tags(element.get("name"))
    if "glow" in marks:
        out["glow"] = True
    for use in USES:
        if use in marks:
            out["use"] = use
    return out


def wrapped(element, drum):
    """圆柱网格的面；内壁和外壁按离轴远近分。"""
    mid = list(drum["at"])
    mid["xyz".index(drum["axis"])] = sum(drum["span"]) / 2
    inner = (drum["radius"] + drum["hollow"]) / 2 if drum["hollow"] else 0
    return mesh_faces(element, drum["axis"], mid, inner * min(1, *drum.get("stretch", (1, 1))))


def number(point, key, who):
    try:
        return float(point.get(key, 0) or 0)
    except (TypeError, ValueError):
        raise ModelError(f"{who}：关键帧只能填数字，不能填表达式") from None


def track(animator, channel, who):
    """一个通道的关键帧：[(时刻, [x, y, z])]，以及要不要缓动。"""
    frames = sorted((k for k in animator.get("keyframes", []) if k.get("channel") == channel), key=lambda k: k["time"])
    out, ease, held = [], False, None
    for frame in frames:
        t, points = float(frame["time"]), frame["data_points"]
        values = [[number(p, k, who) for k in "xyz"] for p in points]
        if held is not None and t - 1e-3 > out[-1][0]:
            out.append((t - 1e-3, held))
        out += [(t, v) for v in values]
        held = values[-1] if frame.get("interpolation") == "step" else None
        ease = ease or frame.get("interpolation") in ("catmullrom", "bezier")
    return out, ease


def fine(v):
    """时间类的数：周期、相位、关键帧时刻，取整太狠会错开节拍。"""
    return tidy(v, 7)


def curve(keys, values, period, ease, phase):
    pairs = [[fine(t), fine(v)] for (t, _), v in zip(keys, values)]
    if pairs[0][0] > 0:
        pairs.insert(0, [0, pairs[0][1]])
    if pairs[-1][0] < period - 1e-5:
        pairs.append([fine(period), pairs[-1][1]])
    return {"period": fine(period), "phase": fine(phase), "keys": pairs, "ease": ease}


def rotation_op(animator, pivot, period, phase, who):
    keys, ease = track(animator, "rotation", who)
    axes = [a for a in range(3) if any(abs(v[a]) > 1e-4 for _, v in keys)]
    if not axes:
        if not keys:
            return []
        # 全是零的摆动也要留着：脚本用它把一块标成“会动的”，不参加碰撞和占格检查。
        return [{"swing": {"axis": "x", "pivot": pivot, "curve": curve(keys, [0] * len(keys), period, False, phase)}}]
    if len(axes) > 1:
        raise ModelError(f"{who}：一层组只能绕一根轴转，两根轴就套两层组")
    axis = axes[0]
    values = [v[axis] for _, v in keys]
    turned = values[-1] - values[0]
    steady = not ease and len(keys) == 2 and keys[0][0] == 0 and abs(keys[1][0] - period) < 1e-3
    if steady and abs(turned) > 1 and abs(turned / 360 - round(turned / 360)) < 1e-6:
        each = fine(period / (turned / 360))
        return [{"spin": {"axis": "xyz"[axis], "pivot": pivot, "period": each, "phase": tidy(values[0])}}]
    return [{"swing": {"axis": "xyz"[axis], "pivot": pivot, "curve": curve(keys, values, period, ease, phase)}}]


def slide_ops(animator, period, phase, who):
    keys, ease = track(animator, "position", who)
    if not any(abs(c) > 1e-4 for _, v in keys for c in v):
        # 原地不动的平移和缩放同样要留着，理由见 rotation_op。
        return [{"slide": {"dir": [1, 0, 0], "curve": curve(keys, [0] * len(keys), period, False, phase)}}] if keys else []
    far = max((v for _, v in keys), key=lambda v: math.hypot(*v))
    sign = 1 if max(far, key=abs) > 0 else -1
    way = [sign * c / math.hypot(*far) for c in far]
    along = [sum(a * b for a, b in zip(v, way)) for _, v in keys]
    if all(math.dist(v, [s * c for c in way]) < 1e-3 for (_, v), s in zip(keys, along)):
        return [{"slide": {"dir": [fine(c) for c in way], "curve": curve(keys, along, period, ease, phase)}}]
    # 走的不是直线：三根轴各一个平移，叠起来。
    return [{"slide": {"dir": [int(a == k) for k in range(3)], "curve": curve(keys, [v[a] for _, v in keys], period, ease, phase)}}
            for a in range(3) if any(abs(v[a]) > 1e-4 for _, v in keys)]


def swell_op(animator, pivot, period, phase, who):
    keys, ease = track(animator, "scale", who)
    if not keys:
        return []
    if any(max(v) - min(v) > 1e-4 for _, v in keys):
        raise ModelError(f"{who}：缩放只能三个方向一起")
    return [{"swell": {"pivot": pivot, "curve": curve(keys, [v[0] for _, v in keys], period, ease, phase)}}]


def group_ops(group, animations):
    """这一层组自己的动作：先缩放、再转、再平移，和编辑器里看到的一样。"""
    who = group.get("name") or group["uuid"]
    pivot = [tidy(v) for v in group.get("origin", (0, 0, 0))]
    phase = float(tags(group.get("name")).get("phase") or 0)
    if any(abs(r) > 1e-4 for r in group.get("rotation", ())):
        raise ModelError(f"{who}：组本身不能转角度，请转里面的方块，或用动画")
    out = []
    for animation in animations:
        animator = animation.get("animators", {}).get(group["uuid"])
        if animator:
            period = float(animation["length"])
            out += swell_op(animator, pivot, period, phase, who)
            out += rotation_op(animator, pivot, period, phase, who)
            out += slide_ops(animator, period, phase, who)
    return out


def rig_groups(model):
    """工程文件里的全部部件，按直接装着它们的组分开。"""
    if float(model.get("meta", {}).get("format_version", "0")) < 5:
        raise ModelError("工程文件格式太旧，请用 5.0 以上的版本打开后另存一次")
    textures = [re.sub(r"\.png$", "", t["name"]) for t in model.get("textures", [])]
    if bad := [t for t in textures if t.startswith("rig_") and not re.fullmatch(r"rig_[a-z0-9_]+", t)]:
        raise ModelError(f"rig_ 开头的现成材质名只用小写英文数字下划线：{bad}")
    elements = {e["uuid"]: e for e in model.get("elements", [])}
    groups = {g["uuid"]: g for g in model.get("groups", [])}
    animations = model.get("animations", [])
    out, loose = [], []

    def walk(nodes, inherited, holder):
        for node in nodes:
            if isinstance(node, str):
                element = elements.get(node)
                if element and element.get("export") is not False and (part := solid(element, textures)):
                    holder.append(part)
                continue
            group = {**node, **groups.get(node["uuid"], {})}
            if group.get("export") is False:
                continue
            marks = tags(group.get("name"))
            state = {
                "ops": group_ops(group, animations) + inherited["ops"],
                "when": [k for k in LOOKS if k in marks] or inherited["when"],
                "always": "always" in marks or inherited["always"],
            }
            mine = {k: v for k, v in state.items() if v}
            own = []
            out.append((mine, own))
            walk(node.get("children", []), state, own)

    walk(model.get("outliner", []), {"ops": [], "when": [], "always": False}, loose)
    out.insert(0, ({}, loose))
    return [{**mine, "solids": solids} for mine, solids in out if solids]
