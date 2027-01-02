"""机器中远两档自动简化与低模覆盖校验（与 `client/src/voxel/rig/simplify.rs` 规则一致，只用标准库）。"""
import copy
import math

from gen_bodies_extent import swung

MID_AABB_TOL = 2.0
FAR_AABB_TOL = 4.0

MID_TRIM_MIN_MID = 2.5
MID_TRIM_MIN_MAX = 4.0
MID_HOLLOW_MIN_RADIUS = 2.5
MID_DRUM_MIN_SIDES = 6
MID_DRUM_MAX_SIDES = 8

FAR_GLOW_MIN_MAX = 2.0
FAR_TRIM_MIN_THIN = 1.0
FAR_TRIM_MIN_MID = 6.0
FAR_TRIM_MIN_MAX = 8.0
FAR_ROD_MIN_MID = 3.0
FAR_ROD_MIN_MAX = 4.0
FAR_DRUM_MAX_SIDES = 4

# 手做低模覆盖 `check` 允许的整体外框偏差（含内缩与外扩，造型单位，16 = 1 格）。
CHECK_AABB_TOL = {"mid": 4.0, "far": 8.0}
TIERS = ("mid", "far")
STATES = ("run", "idle", "fault")


def _drum_bounds(d):
    axis = "xyz".index(d["axis"])
    a, b = (axis + 1) % 3, (axis + 2) % 3
    stretch = d.get("stretch", (1.0, 1.0))
    ra = abs(d["radius"]) * abs(stretch[0])
    rb = abs(d["radius"]) * abs(stretch[1])
    lo_s, hi_s = min(d["span"]), max(d["span"])
    lo, hi = [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]
    lo[axis], hi[axis] = lo_s, hi_s
    lo[a], hi[a] = d["at"][a] - ra, d["at"][a] + ra
    lo[b], hi[b] = d["at"][b] - rb, d["at"][b] + rb
    return lo, hi


def solid_bounds(solid):
    """单个实体在组局部坐标中的轴对齐包围盒 `(lo, hi)`。"""
    if "box" in solid:
        box = solid["box"]
        lo = [min(box[k], box[k + 3]) for k in range(3)]
        hi = [max(box[k], box[k + 3]) for k in range(3)]
    else:
        lo, hi = _drum_bounds(solid["drum"])
    turn = solid.get("turn")
    if not turn:
        return lo, hi
    corners = [swung(turn, [(lo, hi)[(n >> k) & 1][k] for k in range(3)]) for n in range(8)]
    return [min(p[k] for p in corners) for k in range(3)], [max(p[k] for p in corners) for k in range(3)]


def union_bounds(solids):
    """多个实体的并集包围盒；空列表返回 `None`。"""
    if not solids:
        return None
    bounds = [solid_bounds(s) for s in solids]
    lo = [min(b[0][k] for b in bounds) for k in range(3)]
    hi = [max(b[1][k] for b in bounds) for k in range(3)]
    return lo, hi


def _sorted_extents(lo, hi):
    return sorted(max(0.0, hi[k] - lo[k]) for k in range(3))


def _solid_rank(lo, hi):
    ext = _sorted_extents(lo, hi)
    return ext[0] * ext[1] * ext[2], ext[2]


def _keep_solid(solid, lo, hi, tier):
    if solid.get("skin"):
        return True
    ext = _sorted_extents(lo, hi)
    usage = solid.get("use")
    if tier == "mid":
        if solid.get("glow"):
            return True
        if usage == "trim":
            return ext[1] >= MID_TRIM_MIN_MID and ext[2] >= MID_TRIM_MIN_MAX
        return True
    if "drum" in solid and solid["drum"].get("hollow", 0.0) > 0.0:
        return False
    if usage == "climb":
        return False
    if solid.get("glow"):
        return ext[2] >= FAR_GLOW_MIN_MAX
    if usage == "trim":
        return ext[0] >= FAR_TRIM_MIN_THIN and ext[1] >= FAR_TRIM_MIN_MID and ext[2] >= FAR_TRIM_MIN_MAX
    return ext[1] >= FAR_ROD_MIN_MID and ext[2] >= FAR_ROD_MIN_MAX


def _simplify_solid(solid, tier):
    out = copy.deepcopy(solid)
    if out.get("skin"):
        return out
    out.pop("hide", None)  # 相邻装饰可能已去掉，避免导出隐藏面遮挡错误
    if "drum" in out:
        drum = out["drum"]
        sides = int(drum["sides"])
        if tier == "mid":
            drum["sides"] = max(3, min(sides, max(MID_DRUM_MIN_SIDES, min(MID_DRUM_MAX_SIDES, math.ceil(sides / 2)))))
            if drum["radius"] < MID_HOLLOW_MIN_RADIUS:
                drum["hollow"] = 0.0
        else:
            drum["hollow"] = 0.0
            drum["sides"] = max(3, min(FAR_DRUM_MAX_SIDES, sides))
    return out


def _best_candidate(solids, bounds, only_glow):
    picks = [
        (i, (bool(s.get("glow")), *_solid_rank(*bounds[i]), -i))
        for i, s in enumerate(solids)
        if not only_glow or s.get("glow")
    ]
    return max(picks, key=lambda item: item[1])[0] if picks else None


def _ensure_bounds(solids, bounds, tol, kept):
    if not kept:
        return
    orig_lo = [min(b[0][k] for b in bounds) for k in range(3)]
    orig_hi = [max(b[1][k] for b in bounds) for k in range(3)]
    cur_lo = [min(bounds[i][0][k] for i in kept) for k in range(3)]
    cur_hi = [max(bounds[i][1][k] for i in kept) for k in range(3)]
    for axis in range(3):
        if cur_lo[axis] - orig_lo[axis] > tol:
            candidates = [i for i in range(len(solids)) if i not in kept]
            if candidates:
                idx = min(candidates, key=lambda i: (bounds[i][0][axis], -_solid_rank(*bounds[i])[0], i))
                kept.add(idx)
                cur_lo = [min(cur_lo[k], bounds[idx][0][k]) for k in range(3)]
                cur_hi = [max(cur_hi[k], bounds[idx][1][k]) for k in range(3)]
        if orig_hi[axis] - cur_hi[axis] > tol:
            candidates = [i for i in range(len(solids)) if i not in kept]
            if candidates:
                idx = max(candidates, key=lambda i: (bounds[i][1][axis], _solid_rank(*bounds[i])[0], -i))
                kept.add(idx)
                cur_lo = [min(cur_lo[k], bounds[idx][0][k]) for k in range(3)]
                cur_hi = [max(cur_hi[k], bounds[idx][1][k]) for k in range(3)]


def simplify_group(group, tier):
    """按中档或远档简化单组实体，保留动作与状态标记。"""
    if tier not in TIERS:
        raise ValueError(f"未知细节档位 {tier}（应为 mid 或 far）")
    solids = group["solids"]
    bounds = [solid_bounds(s) for s in solids]
    kept = {i for i, (s, b) in enumerate(zip(solids, bounds)) if _keep_solid(s, b[0], b[1], tier)}
    if not kept and solids:
        pick = _best_candidate(solids, bounds, False)
        if pick is not None:
            kept.add(pick)
    if any(s.get("glow") for s in solids) and not any(solids[i].get("glow") for i in kept):
        pick = _best_candidate(solids, bounds, True)
        if pick is not None:
            kept.add(pick)
    tol = MID_AABB_TOL if tier == "mid" else FAR_AABB_TOL
    _ensure_bounds(solids, bounds, tol, kept)
    out = {k: copy.deepcopy(v) for k, v in group.items() if k != "solids"}
    out["solids"] = [_simplify_solid(solids[i], tier) for i in sorted(kept)]
    return out


def simplify_rig(rig, tier):
    """按中档或远档简化整台机器造型，用于导出 `.bbmodel` 低模起点。"""
    if tier not in TIERS:
        raise ValueError(f"未知细节档位 {tier}（应为 mid 或 far）")
    out = {k: copy.deepcopy(v) for k, v in rig.items() if k not in ("groups", "lod_mid", "lod_far")}
    out["groups"] = [simplify_group(g, tier) for g in rig["groups"]]
    return out


def _state_solids(rig, look):
    return [s for g in rig["groups"] if not g.get("when") or look in g["when"] for s in g["solids"]]


def validate_lod_override(label, base_rig, lod_rig, tier):
    """核对低模覆盖非空、各可见状态不空，且外框相对精细模型偏差不超过约定值。"""
    if tier not in CHECK_AABB_TOL:
        raise ValueError(f"{label}：未知细节档位 {tier}")
    base_solids = [s for g in base_rig["groups"] for s in g["solids"]]
    lod_solids = [s for g in lod_rig["groups"] for s in g["solids"]]
    if not lod_solids:
        raise ValueError(f"{label}：低模没有任何实体")
    for look in STATES:
        if _state_solids(base_rig, look) and not _state_solids(lod_rig, look):
            raise ValueError(f"{label}：状态 [{look}] 在低模下变空了")
    base_box = union_bounds(base_solids)
    lod_box = union_bounds(lod_solids)
    if base_box is None or lod_box is None:
        return 0.0
    tol = CHECK_AABB_TOL[tier]
    max_diff = 0.0
    for axis, name in enumerate("xyz"):
        for side, diff in (("min", abs(lod_box[0][axis] - base_box[0][axis])), ("max", abs(lod_box[1][axis] - base_box[1][axis]))):
            max_diff = max(max_diff, diff)
            if diff > tol + 1e-4:
                raise ValueError(f"{label}：{tier} 低模外框在 {name}.{side} 偏差 {diff:.2f}，超过允许值 {tol:.2f}")
    return max_diff
