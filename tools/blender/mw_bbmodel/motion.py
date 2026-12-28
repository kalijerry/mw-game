"""组（空物体）上的动画 ⇄ 原件的关键帧。"""
import uuid

import bpy
from bpy_extras.anim_utils import action_get_channelbag_for_slot

from .common import FPS
from .space import model_angles, scene_angles, tidy, to_model, to_scene

PATHS = {"rotation": "rotation_euler", "position": "location", "scale": "scale"}
KINDS = {"LINEAR": "linear", "CONSTANT": "step", "BEZIER": "catmullrom"}
SHAPE = {"linear": "LINEAR", "step": "CONSTANT", "catmullrom": "BEZIER", "bezier": "BEZIER"}


def number(value):
    try:
        return float(value or 0)
    except (TypeError, ValueError):
        return 0.0


def placed(channel, rest, value):
    """原件的关键帧数值 → 空物体上的绝对值。"""
    if channel == "scale":
        return (value[0], value[2], value[1])
    delta = to_scene(value) if channel == "position" else scene_angles(value)
    return tuple(r + d for r, d in zip(rest, delta))


def offset(channel, rest, value):
    if channel == "scale":
        return (value[0], value[2], value[1])
    delta = tuple(v - r for v, r in zip(value, rest))
    return to_model(delta) if channel == "position" else model_angles(delta)


def rest_of(empty):
    stored = empty.get("mw_rest")
    if stored:
        return {"rotation": list(stored[3:6]), "position": list(stored[0:3]), "scale": list(stored[6:9])}
    return {"rotation": list(empty.rotation_euler), "position": list(empty.location), "scale": list(empty.scale)}


def curves(empty):
    data = empty.animation_data
    if not data or not data.action or not data.action_slot:
        return []
    bag = action_get_channelbag_for_slot(data.action, data.action_slot)
    return list(bag.fcurves) if bag else []


def load(empty, animation, animator):
    rest = rest_of(empty)
    empty["mw_rest"] = [*rest["position"], *rest["rotation"], *rest["scale"]]
    empty["mw_anim"] = animation["uuid"]
    shapes = {}
    for key in sorted(animator.get("keyframes", []), key=lambda k: k["time"]):
        channel = key.get("channel")
        if channel not in PATHS:
            continue
        point = key["data_points"][-1]
        value = placed(channel, rest[channel], [number(point.get(a)) for a in "xyz"])
        frame = key["time"] * FPS
        setattr(empty, PATHS[channel], value)
        empty.keyframe_insert(PATHS[channel], frame=frame)
        shapes[(PATHS[channel], round(frame, 2))] = SHAPE.get(key.get("interpolation"), "LINEAR")
    for curve in curves(empty):
        for point in curve.keyframe_points:
            point.interpolation = shapes.get((curve.data_path, round(point.co.x, 2)), point.interpolation)
        curve.modifiers.new("CYCLES")
        curve.update()
    for path, value in (("location", rest["position"]), ("rotation_euler", rest["rotation"]), ("scale", rest["scale"])):
        setattr(empty, path, value)


def read(empty):
    """空物体上现在的关键帧，按通道：[(时刻, xyz, 插值)]。"""
    rest, out = rest_of(empty), {}
    found = curves(empty)
    for channel, path in PATHS.items():
        mine = {c.array_index: c for c in found if c.data_path == path}
        if not mine:
            continue
        times = {}
        for curve in mine.values():
            for point in curve.keyframe_points:
                times[round(point.co.x, 3)] = (point.co.x, point.interpolation)
        for _, (frame, shape) in sorted(times.items()):
            value = [mine[i].evaluate(frame) if i in mine else rest[channel][i] for i in range(3)]
            xyz = [tidy(v) for v in offset(channel, rest[channel], value)]
            out.setdefault(channel, []).append((tidy(frame / FPS, 5), xyz, KINDS.get(shape, "catmullrom")))
    return out


def unchanged(animator, now):
    old = {}
    for key in sorted(animator.get("keyframes", []), key=lambda k: k["time"]):
        if key.get("channel") in PATHS:
            value = [number(key["data_points"][-1].get(a)) for a in "xyz"]
            shape = KINDS[SHAPE.get(key.get("interpolation"), "LINEAR")]
            frames = old.setdefault(key["channel"], [])
            if frames and abs(frames[-1][0] - key["time"]) < 2e-4:  # 同一时刻的两帧，场景里只留后一个
                frames.pop()
            frames.append((key["time"], value, shape))
    if old.keys() != now.keys():
        return False
    return all(len(a) == len(now[c]) and all(
        abs(t - u) < 1e-3 and s == r and all(abs(x - y) < 2e-2 for x, y in zip(v, w))
        for (t, v, s), (u, w, r) in zip(a, now[c])) for c, a in old.items())


def keyframes(now):
    return [{"channel": channel, "time": t, "uuid": str(uuid.uuid4()), "interpolation": shape,
             "data_points": [dict(zip("xyz", value))]}
            for channel, frames in now.items() for t, value, shape in frames]


def save(doc, bones):
    """`bones` 是 组编号 → 空物体。没改过的动画原样写回。"""
    animations = [{**a, "animators": dict(a.get("animators", {}))} for a in doc.get("animations", [])]
    for bone, empty in bones.items():
        now, source = read(empty), empty.get("mw_anim")
        old = next((a for a in animations if a["uuid"] == source and bone in a["animators"]), None)
        if old is not None:
            if unchanged(old["animators"][bone], now):
                continue
            animator = old["animators"].pop(bone)
        else:
            animator = {"name": empty.name[:8], "type": "bone"}
        if not now:
            continue
        last = max(t for frames in now.values() for t, _, _ in frames)
        before = max((k["time"] for k in animator.get("keyframes", [])), default=None)
        home = old if old is not None and before is not None and abs(last - before) < 1e-3 else None
        length = home["length"] if home else last
        if length <= 0:
            continue
        if home is None:
            home = next((a for a in animations if abs(a["length"] - length) < 1e-3), None)
        if home is None:
            home = {"uuid": str(uuid.uuid4()), "name": f"cycle_{length:.4g}s", "loop": "loop", "length": length,
                    "snapping": FPS, "animators": {}}
            animations.append(home)
        home["animators"][bone] = {**animator, "keyframes": keyframes(now)}
    for animation in animations:
        animation["animators"] = {k: v for k, v in animation["animators"].items() if k in bones}
    return [a for a in animations if a["animators"]]
