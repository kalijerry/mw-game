"""校验并核对目标分辨率无抖动 motion_gt.rg16f 与公开超采样字段约定。

用法：
  python3 -B motion_gt.py <数据根目录> [--val-root <验证根目录>] [--json]
本工具只读取本地导出目录与清单，不引入任何外部模型权重或第三方读取器。
"""

import argparse
import json
import math
from pathlib import Path

import numpy as np

from dataset import clips

CUT_DISTANCE = 8.0
EXPECTED_SPEC = {
    "file": "motion_gt.rg16f",
    "format": "rg16f",
    "jittered": False,
    "direction": "current_to_previous",
    "sign": "+x_prev_right_+y_prev_down",
    "unit": "fraction_of_display_size",
    "depth_direction": "near_0_far_1",
    "first_frame_invalid": True,
    "invalid_value": [0.0, 0.0],
}

REMAINING_GAPS = [
    "颜色空间：color/reference 为未曝光色调映射的线性 HDR，若目标模型要求 sRGB/LDR、PQ 或 HLG 需在外部适配层转换。",
    "深度方向：当前导出的 depth.f32 为 [0, 1]（近 0 远 1），若目标模型要求反向深度或线性视空间深度需另行转换。",
    "运动约定：motion_gt.rg16f 为当前指向上一帧、按输出宽高归一化（+x 右、+y 下、f16），若目标模型要求相反方向、像素单位或 NDC 需显式换算。",
    "天空云层：无几何命中的天空像素仅做纯旋转重投影，不含体积云飘动。",
    "半透明材质：水面与玻璃内芯跳过写入并保留背景运动向量，仅玻璃实心边框（alpha >= 0.9）参与深度与运动。",
    "覆盖范围：--motion-gt 当前接入内置离线场景（train/validation）；真实世界与八景（export_world/export_vista）尚未接入。",
    "外部读取器与许可：仓库不含公开预训练权重、外部官方数据读取器或训练代码；微调与再分发许可须在仓库外单独核对。",
]


def load_motion_gt(clip, index):
    """读取单帧 output 分辨率无抖动 motion_gt.rg16f，返回 (H, W, 2) float32 数组。"""
    meta = clip.meta
    if meta.get("motion_gt") is not True:
        raise ValueError(f"{clip.label} 未开启 motion_gt 导出")
    spec = meta.get("motion_gt_spec")
    if not isinstance(spec, dict):
        raise ValueError(f"{clip.label} 缺少 motion_gt_spec")
    for key, expected in EXPECTED_SPEC.items():
        if spec.get(key) != expected:
            raise ValueError(f"{clip.label} motion_gt_spec.{key} 不符：{spec.get(key)!r}")
    display = meta["display"]
    if spec.get("size") != display:
        raise ValueError(f"{clip.label} motion_gt_spec.size 与 display 不符")

    w, h = display
    path = clip.root / f"{index:04d}" / "motion_gt.rg16f"
    raw_size = path.stat().st_size
    if raw_size != w * h * 4:
        raise ValueError(f"{path} 长度 {raw_size} 与输出尺寸 {w}x{h} Rg16Float 不符")
    data = np.fromfile(path, dtype="<f2").reshape(h, w, 2)
    if not np.isfinite(data).all():
        raise ValueError(f"{path} 含非有限数")
    return data.astype(np.float32, copy=False)


def _eye_dist(a, b):
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)))


def _verify_invalidation(clip, index, flow):
    frames = clip.meta["frames"]
    info = frames[index]
    for key in ("motion_gt_valid", "motion_gt_cut", "motion_gt_invalid_reason"):
        if key not in info:
            raise ValueError(f"{clip.label} 帧 {index} 缺少 {key}")
    is_cut = index == 0 or info["reset"] is True
    reason = "first_frame" if is_cut else None
    if not is_cut and _eye_dist(info["eye"], frames[index - 1]["eye"]) > CUT_DISTANCE:
        is_cut = True
        reason = "camera_cut"
    if info["motion_gt_cut"] is not is_cut or info["motion_gt_valid"] is is_cut:
        raise ValueError(f"{clip.label} 帧 {index} 失效标记与相机状态不一致")
    if info["motion_gt_invalid_reason"] != reason:
        raise ValueError(f"{clip.label} 帧 {index} 失效原因不符：{info['motion_gt_invalid_reason']!r}")
    if is_cut and np.any(flow != 0):
        raise ValueError(f"{clip.label} 帧 {index} 失效帧 motion_gt 必须为零")


def audit_seed_split(train_clips, val_clips):
    """确认训练集与验证集的完整种子和低 61 位基础种子均无重合。"""
    base_mask = (1 << 61) - 1
    train_full = {c.meta["seed"] for c in train_clips}
    val_full = {c.meta["seed"] for c in val_clips}
    train_base = {s & base_mask for s in train_full}
    val_base = {s & base_mask for s in val_full}
    full_overlap = sorted(train_full & val_full)
    base_overlap = sorted(train_base & val_base)
    if full_overlap or base_overlap:
        raise ValueError(f"训练与验证种子重合：full={full_overlap}, base={base_overlap}")
    return {
        "train_seeds": len(train_full),
        "val_seeds": len(val_full),
        "full_overlap": full_overlap,
        "base_overlap": base_overlap,
    }


def _reprojection_check(clip, index, flow):
    """统计有效帧运动幅值分布（静止机位返回最大绝对值，走动返回平均模长）。"""
    curr = clip.meta["frames"][index]
    if curr.get("motion_gt_valid") is not True:
        return None
    if clip.meta["path"] == "still":
        return float(np.abs(flow).max())
    return float(np.linalg.norm(flow, axis=-1).mean())


def audit_clip(clip):
    """核对单段序列的全部 motion_gt 帧、字节体积、统计量和公开字段。"""
    total_bytes = 0
    valid_frames = 0
    invalid_frames = 0
    max_abs = 0.0
    still_max = 0.0
    sample_stats = []
    for i in range(len(clip.meta["frames"])):
        flow = load_motion_gt(clip, i)
        _verify_invalidation(clip, i, flow)
        path = clip.root / f"{i:04d}" / "motion_gt.rg16f"
        total_bytes += path.stat().st_size
        cur_max = float(np.abs(flow).max())
        max_abs = max(max_abs, cur_max)
        if clip.meta["frames"][i]["motion_gt_valid"]:
            valid_frames += 1
            val = _reprojection_check(clip, i, flow)
            if clip.meta["path"] == "still" and val is not None:
                still_max = max(still_max, val)
            sample_stats.append(val)
        else:
            invalid_frames += 1

    first_dir = clip.root / "0000"
    available_fields = sorted(p.name for p in first_dir.iterdir() if p.is_file())
    return {
        "label": clip.label,
        "split": clip.meta["split"],
        "scene": clip.meta["scene"],
        "path": clip.meta["path"],
        "seed": clip.meta["seed"],
        "display": clip.meta["display"],
        "render": clip.meta["render"],
        "frames": len(clip.meta["frames"]),
        "valid_frames": valid_frames,
        "invalid_frames": invalid_frames,
        "motion_gt_bytes": total_bytes,
        "max_abs_motion": max_abs,
        "still_max_abs_motion": still_max if clip.meta["path"] == "still" else None,
        "available_fields": available_fields,
        "color_space": "linear_hdr" if clip.meta.get("linear") else "unknown",
        "license_note": "project_rendered_only_no_external_weights",
        "remaining_gaps": REMAINING_GAPS,
    }


def _collect_split(root, split):
    try:
        return clips(Path(root), split)
    except ValueError as exc:
        if "没有 " in str(exc):
            return []
        raise


def main():
    parser = argparse.ArgumentParser(description="核对 motion_gt.rg16f 导出与公开超采样约定")
    parser.add_argument("root", help="训练或验证数据根目录")
    parser.add_argument("--val-root", help="可选的独立验证数据根目录")
    parser.add_argument("--json", action="store_true", help="输出完整 JSON 报告")
    args = parser.parse_args()

    train_clips = _collect_split(args.root, "train")
    val_clips = _collect_split(args.val_root or args.root, "validation")
    if not train_clips and not val_clips:
        raise SystemExit("未找到任何 train 或 validation 序列")

    report = {
        "clips": [audit_clip(c) for c in (*train_clips, *val_clips)],
        "seed_audit": audit_seed_split(train_clips, val_clips) if train_clips and val_clips else None,
        "remaining_gaps": REMAINING_GAPS,
    }
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        for item in report["clips"]:
            print(
                f"{item['split']}/{item['label']}: {item['display'][0]}x{item['display'][1]} "
                f"frames={item['frames']} valid={item['valid_frames']} invalid={item['invalid_frames']} "
                f"bytes={item['motion_gt_bytes']} max_abs={item['max_abs_motion']:.6f} "
                f"fields={','.join(item['available_fields'])}"
            )
        if report["seed_audit"]:
            print(f"seed_audit: {report['seed_audit']}")
        print(f"remaining_gaps: {len(REMAINING_GAPS)} 项")


if __name__ == "__main__":
    main()
