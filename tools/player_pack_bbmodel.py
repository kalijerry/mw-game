"""玩家人物模型包 `.bbmodel` 检查辅助（供 `tools/player_pack_check.py` 调用）。"""
import json
import math
import re

from rig_model_import import ModelError

MAX_PARTS = 128
MAX_JOINTS = 32
MAX_KEYFRAMES = 64
VALID_ID = re.compile(r"^[a-z0-9_-]{1,48}$")
SLOTS = (
    "face", "skin", "hair", "coat", "coat_front", "coat_back", "sleeve",
    "pants", "boot", "glove", "accent", "metal", "pack", "lens",
)
BONES = {
    "hips": (None, (0.0, 31.0, 0.0)),
    "torso": ("hips", (0.0, 33.0, 0.0)),
    "head": ("torso", (0.0, 55.0, 0.0)),
    "arm_l": ("torso", (-11.5, 53.0, 0.0)),
    "arm_r": ("torso", (11.5, 53.0, 0.0)),
    "fore_l": ("arm_l", (-11.8, 42.0, 0.0)),
    "fore_r": ("arm_r", (11.8, 42.0, 0.0)),
    "thigh_l": ("hips", (-4.5, 31.0, 0.0)),
    "thigh_r": ("hips", (4.5, 31.0, 0.0)),
    "shin_l": ("thigh_l", (-4.5, 16.5, 0.0)),
    "shin_r": ("thigh_r", (4.5, 16.5, 0.0)),
}
FACES = ("north", "south", "east", "west", "up", "down")
SCALE = 40.0 / 16.0


def _tags(raw):
    out = {}
    for item in re.findall(r"\[([^\]]+)\]", raw or ""):
        parts = item.strip().split(None, 1)
        if parts:
            out[parts[0]] = parts[1].strip() if len(parts) > 1 else ""
    return out


def _strip_tags(raw):
    return re.sub(r"\s*\[[^\]]+\]", "", raw or "").strip()


def _inside(vals, label):
    if any(not math.isfinite(v) or abs(v) > 160.0 for v in vals):
        raise ModelError(f"{label}：坐标超出 -160..=160（游戏单位 1/40 格）")


def _turn_matrix(deg):
    (a, b, c), (d, e, f) = [[fn(math.radians(v)) for v in deg] for fn in (math.cos, math.sin)]
    return [b * c, -b * f, e, a * f + d * e * c, a * c - d * e * f, -d * b, d * f - a * e * c, d * c + a * e * f, a * b]


def _check_keys(group, animations, label):
    found = []
    for anim in animations:
        frames = ((anim.get("animators") or {}).get(group["uuid"]) or {}).get("keyframes") or []
        if not frames:
            continue
        if found:
            raise ModelError(f"{label}：一个关节只能在一段动画里动")
        for frame in sorted(frames, key=lambda f: f.get("time", 0)):
            if frame.get("channel") != "rotation":
                raise ModelError(f"{label}：关节动画只能是 rotation")
            if frame.get("interpolation", "linear") != "linear":
                raise ModelError(f"{label}：关键帧必须使用 linear 插值")
            pt = (frame.get("data_points") or [{}])[0]
            try:
                t = float(frame["time"])
                xyz = [float(pt.get(k, 0) or 0) for k in "xyz"]
            except (KeyError, TypeError, ValueError) as err:
                raise ModelError(f"{label}：关键帧只接受数字") from err
            if not math.isfinite(t) or any(not math.isfinite(v) for v in xyz):
                raise ModelError(f"{label}：关键帧含非有限数")
            found.append((t, xyz))
    still = group.get("rotation") or [0, 0, 0]
    if any(abs(v) > 1e-4 for v in still):
        if found:
            raise ModelError(f"{label}：组旋转和动画不能同时使用")
        if any(abs(v) > 360 for v in still):
            raise ModelError(f"{label}：角度超出 -360..=360")
        return
    if not found:
        return
    times = [t for t, _ in found]
    if len(found) > MAX_KEYFRAMES or times[0] != 0 or times[-1] > 60 or any(b <= a for a, b in zip(times, times[1:])):
        raise ModelError(f"{label}：关键帧须从 0 秒起严格递增、最长 60 秒、最多 {MAX_KEYFRAMES} 帧")
    if any(abs(v) > 360 for _, xyz in found for v in xyz):
        raise ModelError(f"{label}：角度超出 -360..=360")
    if len(found) > 1 and any(abs(x - y) >= 1e-4 for x, y in zip(_turn_matrix(found[0][1]), _turn_matrix(found[-1][1]))):
        raise ModelError(f"{label}：循环关键帧首尾姿态须一致")


def check_bbmodel(name, data):
    """校验 `.bbmodel` 内容，返回 `(部件数, 关节数)`。"""
    try:
        model = json.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as err:
        raise ModelError(f"{name} 解析失败：{err}") from err
    try:
        ver = float(model.get("meta", {}).get("format_version", "0"))
    except (TypeError, ValueError) as err:
        raise ModelError(f"{name}：format_version 无效") from err
    if not math.isfinite(ver) or ver < 5:
        raise ModelError(f"{name}：format_version 必须 >= 5.0")
    tex_names = [re.sub(r"\.png$", "", t.get("name", "")) for t in model.get("textures", [])]
    groups = {g["uuid"]: g for g in model.get("groups", []) if "uuid" in g}
    elements = {e["uuid"]: e for e in model.get("elements", []) if "uuid" in e}
    owner, tips, joints, seen_bones = {}, {}, {}, set()

    def walk(nodes, parent):
        for node in nodes:
            if isinstance(node, str):
                elem = elements.get(node)
                if not elem:
                    continue
                if "tip" in _tags(elem.get("name")):
                    if parent is None:
                        raise ModelError("[tip] 必须放在关节组里")
                    tips[parent] = [(a + b) * 0.5 for a, b in zip(elem["from"], elem["to"])]
                else:
                    owner[node] = parent
                continue
            group = {**node, **groups.get(node.get("uuid"), {})}
            if group.get("export") is False:
                continue
            raw_name = group.get("name") or ""
            bare = _strip_tags(raw_name)
            pivot = [v * SCALE for v in (group.get("origin") or (0, 0, 0))]
            if bare in BONES:
                if bare in seen_bones:
                    raise ModelError(f"重复的人体骨骼组 {bare}")
                seen_bones.add(bare)
                exp_parent, exp_pivot = BONES[bare]
                rot = group.get("rotation") or (0, 0, 0)
                if parent != exp_parent or any(abs(a - b) > 1e-3 for a, b in zip(pivot, exp_pivot)) or any(abs(r) > 1e-4 for r in rot):
                    raise ModelError(f"骨骼 {bare} 不能挪动轴点、旋转或改父子关系")
            else:
                if not VALID_ID.match(bare) or bare in joints:
                    raise ModelError(f"关节名无效或重复：{raw_name}")
                if parent is None:
                    raise ModelError(f"关节 {bare} 必须放在骨骼组内")
                _inside(pivot, bare)
                joints[bare] = (group, pivot)
            walk(node.get("children", []), bare)

    outliner = model.get("outliner")
    if not isinstance(outliner, list):
        raise ModelError(f"{name}：缺少 outliner")
    walk(outliner, None)
    animations = model.get("animations") or []
    for jname, (group, pivot) in joints.items():
        _check_keys(group, animations, jname)
        spring = _tags(group.get("name")).get("spring")
        if spring is not None:
            try:
                freq, damp, limit = [float(v) for v in spring.split()]
            except ValueError as err:
                raise ModelError(f"{jname}：弹簧格式应为 [spring 频率 阻尼 限角]") from err
            if not (0.5 <= freq <= 10 and 0.05 <= damp <= 1 and 1 <= limit <= 85):
                raise ModelError(f"{jname}：弹簧参数超出范围")
            if jname not in tips:
                raise ModelError(f"{jname}：弹簧关节缺少 [tip] 方块")
            tip = [v * SCALE for v in tips[jname]]
            _inside(tip, jname)
            if math.dist(tip, pivot) < 0.1:
                raise ModelError(f"{jname}：[tip] 距轴点须 >= 0.1 游戏单位")
    parts = 0
    for elem in model.get("elements", []):
        uid = elem.get("uuid")
        if uid not in owner or elem.get("export") is False or "base" in _tags(elem.get("name")):
            continue
        kind = elem.get("type", "cube")
        if kind == "mesh":
            raise ModelError("只能使用长方体（cube）部件")
        if kind != "cube":
            continue
        if owner[uid] is None:
            raise ModelError("部件必须放在骨骼组或关节组内")
        label = elem.get("name") or uid
        if not _strip_tags(elem.get("name")):
            raise ModelError(f"{label}：部件要有名字")
        if "pivot" in _tags(elem.get("name")):
            raise ModelError(f"{label}：不支持 [pivot]，请用关节组")
        if any(abs(r) > 1e-4 for r in elem.get("rotation") or ()):
            raise ModelError(f"{label}：部件不能旋转")
        if any(abs(s - 1) > 1e-4 for s in elem.get("stretch") or ()):
            raise ModelError(f"{label}：不支持 stretch")
        grow = float(elem.get("inflate", 0) or 0)
        lo = [min(a, b) - grow for a, b in zip(elem["from"], elem["to"])]
        hi = [max(a, b) + grow for a, b in zip(elem["from"], elem["to"])]
        if any(h - l < 1e-4 for l, h in zip(lo, hi)):
            raise ModelError(f"{label}：厚度为零")
        _inside([v * SCALE for v in lo + hi], label)
        faces = elem.get("faces") or {}
        for face in FACES:
            idx = (faces.get(face) or {}).get("texture")
            if isinstance(idx, bool) or not isinstance(idx, int) or idx < 0 or idx >= len(tex_names):
                raise ModelError(f"{label}：{face} 面缺少贴图")
            if tex_names[idx] not in SLOTS:
                raise ModelError(f"{label}：未知贴图槽 {tex_names[idx]}")
        parts += 1
    if not 1 <= parts <= MAX_PARTS:
        raise ModelError(f"部件数须为 1..={MAX_PARTS}，当前 {parts}")
    if len(joints) > MAX_JOINTS:
        raise ModelError(f"关节数须 <= {MAX_JOINTS}，当前 {len(joints)}")
    return parts, len(joints)
