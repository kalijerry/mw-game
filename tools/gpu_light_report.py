"""从离屏光刻间基准生成时间分布、单变量差分与同帧差图。"""

import argparse
import json
import math
import statistics
from pathlib import Path

from compare_frames import magnitude, peak, pixels

BASE = "baseline"
VARIANTS = (BASE, "no_near_soft_shadows", "no_extra_lamps", "no_contact_ao",
            "no_screen_reflections", "no_voxel_reflections")
STATIONS = ("steppers", "litho_room", "walk", "aerial")
COLUMNS = ("gpu_ms", "light_ms", "cpu_ms")


def distribution(values):
    ordered = sorted(values)
    return {f"p{q}": ordered[(len(ordered) * q - 1) // 100] for q in (50, 95, 99)}


def positive(value):
    return type(value) is int and value > 0


def timing(value):
    return type(value) in (float, int) and math.isfinite(value) and value >= 0


def validate(data):
    if not isinstance(data, dict) or data.get("schema") != "mw-game/gpu-light-bench/v1":
        raise ValueError("请使用光刻间离屏基准 v1 的原始报告")
    if not all(positive(data[k]) for k in ("samples", "rounds", "warmup")):
        raise ValueError("样本、轮数和预热数必须为正整数")
    if len(data["size"]) != 2 or not all(map(positive, data["size"])):
        raise ValueError("分辨率无效")
    if not timing(data["scale"]) or not data["scale"]:
        raise ValueError("渲染比例无效")
    groups = {}
    n = data["samples"]
    for row in data["series"]:
        station, variant = row["station"], row["variant"]
        if station not in STATIONS or variant not in VARIANTS:
            raise ValueError(f"未知机位或变体 {station}/{variant}")
        group = groups.setdefault(station, {})
        frames = row["frames"]
        if variant in group or len(frames) != n * data["rounds"]:
            raise ValueError(f"{station}/{variant} 重复或样本数量不符")
        if row["memory_bytes"] is not None and (type(row["memory_bytes"]) is not int or row["memory_bytes"] < 0):
            raise ValueError("显存记录无效")
        for i, f in enumerate(frames):
            if (f["round"], f["frame"]) != divmod(i, n):
                raise ValueError(f"{station}/{variant} 第 {i} 个样本错位")
            passes = f["passes_ms"]
            if (not isinstance(passes, dict) or not all(map(timing, passes.values()))
                    or not all(timing(f[k]) for k in COLUMNS)
                    or not f["gpu_ms"] or not f["light_ms"]
                    or passes.get("light") != f["light_ms"]):
                raise ValueError(f"{station}/{variant} 第 {i} 个样本的时间戳无效")
        group[variant] = row
    if set(data["stations"]) != set(groups):
        raise ValueError("机位与样本不一致")
    if not groups or any(set(group) != set(VARIANTS) for group in groups.values()):
        raise ValueError("缺少基线或单项诊断，不能比较")
    return groups


def summarize(row, reference, n):
    frames = row["frames"]
    result = {"memory_bytes": row["memory_bytes"]}
    for column in COLUMNS:
        values = [f[column] for f in frames]
        result[column] = distribution(values)
        if column == "gpu_ms":
            slow = sorted(values, reverse=True)[:math.ceil(len(values) / 100)]
            result["gpu_slowest_1pct_mean_ms"] = statistics.mean(slow)
    names = set().union(*(f["passes_ms"] for f in frames))
    result["passes_ms"] = {
        name: distribution([f["passes_ms"].get(name, 0) for f in frames])
        for name in sorted(names)
    }
    if reference is not None:
        delta = {}
        for key in COLUMNS:
            values = [a[key] - b[key] for a, b in zip(reference, frames, strict=True)]
            delta[key] = distribution(values)
            delta[key]["round_p50"] = [
                distribution(values[i:i + n])["p50"] for i in range(0, len(values), n)
            ]
        result["baseline_minus_variant"] = delta
    return result


def compare_images(root, station, size, samples, reference=None):
    import numpy as np
    from PIL import Image

    folder = root / station
    ids = sorted({0, samples // 4, samples // 2, samples * 3 // 4, samples - 1}) if station == "walk" else [0]
    for i in ids:
        base = pixels((reference or root) / station / f"{BASE}-{i:03}.png", size)
        for variant in ((BASE,) if reference else VARIANTS[1:]):
            name = f"{variant}-{i:03}.png"
            other = pixels(folder / name, size)
            delta = other[:, :, :3].astype(np.int16) - base[:, :, :3]
            strength = magnitude(delta)
            value, pos = peak(strength)
            diff = f"diff-{name}"
            Image.fromarray(np.minimum(strength * 8, 255).astype(np.uint8)).save(folder / diff)
            yield {"variant": variant, "frame": i, "changed_pixels": int(np.count_nonzero(strength)),
                   "peak": value, "xy": pos, "rgb_mae": float(np.mean(np.abs(delta))),
                   "diff": f"{station}/{diff}"}


def check_reference(data, other, groups):
    old = validate(other)
    if old.keys() != groups.keys():
        raise ValueError("两次采样的机位不同")
    for key in ("adapter", "backend", "driver", "driver_info", "size", "render_size", "scale",
                "tier", "framegen", "glow", "compat", "upscale", "tile_size_requested",
                "stations", "warmup", "samples", "rounds"):
        if data[key] != other[key]:
            raise ValueError(f"两次采样的 {key} 不同")
    return old


def report(root, reference=None):
    data = json.loads((root / "gpu-light-bench.json").read_text(encoding="utf-8"))
    groups = validate(data)
    result = {k: v for k, v in data.items() if k != "series"}
    result["schema"] = "mw-game/gpu-light-report/v1"
    result["cameras"] = data["stations"]
    result["stations"] = {}
    if reference:
        other = json.loads((reference / "gpu-light-bench.json").read_text(encoding="utf-8"))
        old = check_reference(data, other, groups)
        result["reference_build"] = other["build"]
    lines = ["# 光刻间离屏诊断", "",
             f'{data["adapter"]} / {data["backend"]}，{data["size"]}，比例 {data["scale"]}，'
             f'每轮预热 {data["warmup"]}，采样 {data["samples"]} × {data["rounds"]} 轮。',
             "", "时间单位为毫秒。差值为基线减单项变体，逐帧配对后取分位数，不能相加。",
             "最慢 1% 列为显卡耗时均值。窗口真实帧率、1% low 和插帧呈现延迟均待测。"]
    for station, group in groups.items():
        rows = {}
        lines += ["", f"## {station}", "",
                  "| 变体 | GPU P50/P95/P99 | 最慢 1% | 打光 P50/P95/P99 | 打光差 P50 | CPU P50 | 显存 MiB |",
                  "|---|---:|---:|---:|---:|---:|---:|"]
        for variant in VARIANTS:
            base_frames = None if variant == BASE else group[BASE]["frames"]
            s = summarize(group[variant], base_frames, data["samples"])
            rows[variant] = s
            diff = "—" if variant == BASE else f'{s["baseline_minus_variant"]["light_ms"]["p50"]:.3f}'
            gpu, light = (" / ".join(f"{v:.3f}" for v in s[key].values()) for key in COLUMNS[:2])
            memory = "待测" if s["memory_bytes"] is None else f'{s["memory_bytes"] / 2**20:.1f}'
            lines.append(f'| {variant} | {gpu} | {s["gpu_slowest_1pct_mean_ms"]:.3f} | {light} | '
                         f'{diff} | {s["cpu_ms"]["p50"]:.3f} | {memory} |')
        images = list(compare_images(root, station, tuple(data["size"]), data["samples"]))
        result["stations"][station] = {"variants": rows, "images": images}
        if reference:
            previous = old[station][BASE]["frames"]
            change = summarize(group[BASE], previous, data["samples"])["baseline_minus_variant"]
            pairs = list(compare_images(root, station, tuple(data["size"]), data["samples"], reference))
            result["stations"][station]["reference_minus_current"] = change
            result["stations"][station]["baseline_images"] = pairs
            lines += ["", f'正常画面对照，{other["build"]} 减 {data["build"]}。逐帧差的 P50 为 '
                      f'GPU {change["gpu_ms"]["p50"]:.3f}，打光 {change["light_ms"]["p50"]:.3f}，'
                      f'CPU {change["cpu_ms"]["p50"]:.3f}。']
            for pair in pairs:
                lines.append(f'- 第 {pair["frame"]} 帧改变 {pair["changed_pixels"]} 像素，'
                             f'峰值 {pair["peak"]} 在 {pair["xy"]}。[查看差图]({pair["diff"]})')
        lines += ["", "| 帧 | 单项变体 | 变化像素 | RGB 平均绝对差 | 峰值及坐标 |",
                  "|---:|---|---:|---:|---|"]
        for item in images:
            i, variant = item["frame"], item["variant"]
            lines.append(f'| [{i}]({station}/{BASE}-{i:03}.png) | [{variant}]({station}/{variant}-{i:03}.png) '
                         f'| [{item["changed_pixels"]}]({item["diff"]}) | {item["rgb_mae"]:.4f} '
                         f'| {item["peak"]} @ {item["xy"]} |')
    (root / "gpu-light-report.json").write_text(
        json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    (root / "gpu-light-report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="--gpu-light-bench 的输出目录")
    parser.add_argument("--reference", type=Path, help="另一次运行的目录，额外比较两次正常画面")
    args = parser.parse_args()
    try:
        report(args.directory, args.reference)
    except (OSError, ValueError, KeyError, TypeError, ImportError, OverflowError) as exc:
        parser.error(f"无法生成诊断报告，{exc}")


if __name__ == "__main__":
    main()
