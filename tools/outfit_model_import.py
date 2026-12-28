"""建模软件工程文件 → 衣橱衣物的关节和部件。要 Pillow（只为认出画过的贴图）。
上限和 `client/src/voxel/figure/wardrobe/parse.rs` 一致，在这里先报。"""
import base64
import io
import math
import re

from PIL import Image

from entity_model_import import _game, part_of
from rig_model_import import ModelError, tags, tidy


def _bare(name):
    return re.sub(r"\s*\[[^\]]+\]", "", name or "").strip()


def _turn(values):
    """XYZ 欧拉角（度）→ 旋转矩阵，和游戏一个转法。"""
    (a, b, c), (d, e, f) = [[fn(math.radians(v)) for v in values] for fn in (math.cos, math.sin)]
    return [b * c, -b * f, e, a * f + d * e * c, a * c - d * e * f, -d * b, d * f - a * e * c, d * c + a * e * f, a * b]


def same_turn(a, b):
    return all(abs(x - y) < 1e-4 for x, y in zip(_turn(a), _turn(b)))


def _inside(point, label):
    if any(abs(v) > 160 for v in point):
        raise ModelError(f"{label}：离原点太远了（每个方向最多 {160 * 16 // 40} 单位）")
    return point


def _keys(group, animations, label):
    """这个组的关键帧 [[时刻, x, y, z]]。"""
    found = []
    for animation in animations:
        animator = animation.get("animators", {}).get(group["uuid"])
        frames = (animator or {}).get("keyframes", [])
        if any(f.get("channel") != "rotation" for f in frames):
            raise ModelError(f"{label}：关节的动画只能是旋转")
        if any(f.get("interpolation", "linear") != "linear" for f in frames):
            raise ModelError(f"{label}：关键帧要用线性插值")
        if frames:
            if found:
                raise ModelError(f"{label}：一个关节只能在一段动画里动")
            for frame in sorted(frames, key=lambda f: f["time"]):
                try:
                    turn = [float(frame["data_points"][0].get(k, 0) or 0) for k in "xyz"]
                except (TypeError, ValueError):
                    raise ModelError(f"{label}：关键帧只能填数字") from None
                found.append([tidy(frame["time"])] + [tidy(v) for v in turn])
    still = group.get("rotation") or [0, 0, 0]
    if any(abs(v) > 1e-4 for v in still):
        if found:
            raise ModelError(f"{label}：组上转了角度又做了动画，只留一种")
        return [[0] + [tidy(v) for v in still]]
    if not found:
        return []
    times = [k[0] for k in found]
    if times[0] != 0 or any(b <= a for a, b in zip(times, times[1:])) or times[-1] > 60 or len(found) > 64:
        raise ModelError(f"{label}：关键帧要从 0 秒开始、不重叠、最长 60 秒、最多 64 个")
    if any(abs(v) > 360 for k in found for v in k[1:]):
        raise ModelError(f"{label}：角度要在 -360 到 360 之间")
    if len(found) > 1 and not same_turn(found[0][1:], found[-1][1:]):
        raise ModelError(f"{label}：动画首尾要转到同一个姿势，不然循环时会跳")
    return found


def outfit_of(model, slots, bones, pictures):
    """(关节, 部件, 画过的槽)。`bones` 是基础外观的人体骨骼，`pictures` 是它现在的贴图。"""
    if float(model.get("meta", {}).get("format_version", "0")) < 5:
        raise ModelError("工程文件格式太旧，请用 5.0 以上的版本打开后另存一次")
    textures = model.get("textures", [])
    names = [re.sub(r"\.png$", "", t["name"]) for t in textures]
    groups = {g["uuid"]: g for g in model.get("groups", [])}
    elements = {e["uuid"]: e for e in model.get("elements", [])}
    owner, joints, tips = {}, {}, {}

    def walk(nodes, parent):
        for node in nodes:
            if isinstance(node, str):
                element = elements.get(node, {})
                if "tip" in tags(element.get("name")):
                    tips[parent] = [(a + b) / 2 for a, b in zip(element["from"], element["to"])]
                else:
                    owner[node] = parent
                continue
            group = {**node, **groups.get(node["uuid"], {})}
            if group.get("export") is False:
                continue
            name, pivot = _bare(group.get("name")), _game(group.get("origin", (0, 0, 0)))
            if name in bones:
                moved = any(abs(a - b) > 1e-3 for a, b in zip(pivot, bones[name]["pivot"]))
                if parent != bones[name]["parent"] or moved or any(group.get("rotation") or ()):
                    raise ModelError(f"{name} 是人体骨骼，不能挪、转或改层级；要改请改基础外观")
            else:
                if not re.fullmatch(r"[a-z0-9_-]{1,48}", name) or name in joints:
                    raise ModelError(f"关节组的名字要用小写英文、数字、下划线，且不重复：{group.get('name')}")
                if parent is None:
                    raise ModelError(f"{name}：关节组要放在某个人体骨骼组里")
                joints[name] = (group, parent, pivot)
            walk(node.get("children", []), name)

    walk(model.get("outliner", []), None)
    order = [_bare(g.get("name")) for g in model.get("groups", [])]
    out, placed = [], set(bones)

    def place(name):
        if name in placed:
            return
        group, parent, pivot = joints[name]
        place(parent)
        placed.add(name)
        joint = {"name": name, "parent": parent, "pivot": _inside(pivot, name)}
        if keys := _keys(group, model.get("animations", []), name):
            joint["keys"] = keys
        spring = tags(group.get("name")).get("spring")
        if spring is not None:
            try:
                frequency, damping, limit = (tidy(v) for v in spring.split())
            except ValueError:
                raise ModelError(f"{name}：弹簧写法是 [spring 频率 阻尼 限角]") from None
            if not (0.5 <= frequency <= 10 and 0.05 <= damping <= 1 and 1 <= limit <= 85):
                raise ModelError(f"{name}：弹簧的频率 0.5–10、阻尼 0.05–1、限角 1–85")
            if name not in tips:
                raise ModelError(f"{name}：有弹簧的关节要有一个名叫 [tip] 的小方块标末端")
            tip = _inside(_game(tips[name]), name)
            if math.dist(tip, pivot) < 0.1:
                raise ModelError(f"{name}：[tip] 不能和轴点重合")
            joint["spring"] = {"tip": tip, "frequency": frequency, "damping": damping, "limit": limit}
        out.append(joint)

    for name in sorted(joints, key=lambda n: order.index(n) if n in order else len(order)):
        place(name)
    parts = []
    for element in model.get("elements", []):
        uid = element["uuid"]
        if uid not in owner or element.get("export") is False or "base" in tags(element.get("name")):
            continue
        if element.get("type", "cube") not in ("cube", "mesh"):
            continue
        if owner[uid] is None:
            raise ModelError(f"{element.get('name')}：部件要放在骨骼组或关节组里")
        part = part_of(element, owner[uid], names, slots)
        if "pivot" in part:
            raise ModelError(f"{part['name']}：衣物部件不用 [pivot]，要摆动就放进一个关节组")
        _inside(part["from"] + part["to"], part["name"])
        parts.append(part)
    if not 1 <= len(parts) <= 128 or len(out) > 32:
        raise ModelError(f"要 1 到 128 个部件、最多 32 个关节，现在是 {len(parts)} 个部件、{len(out)} 个关节")
    painted = []
    for slot, texture in zip(names, textures):
        source = texture.get("source") or ""
        if slot in pictures and source.startswith("data:image/png;base64,"):
            image = Image.open(io.BytesIO(base64.b64decode(source.split(",", 1)[1]))).convert("RGBA")
            if image.tobytes() != pictures[slot].convert("RGBA").tobytes():
                painted.append(slot)
    return out, parts, painted
