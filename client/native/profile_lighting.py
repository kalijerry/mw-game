"""按真实提交读光影明细。图、加速结构和 CPU 提交分别计时，插帧按呈现回执统计。"""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import time


def percentiles(values):
    values = sorted(values)
    if not values:
        raise ValueError("没有有效的计时样本")
    return [round(values[math.ceil(q*len(values))-1], 5) for q in (.5, .95, .99)]


def load(log):
    # 忽略正在写入的半行，不忽略已经写完的错误记录。
    with log.open("rb") as f:
        return [json.loads(line) for line in f if line.endswith(b"\n")]


def summarize(rows):
    if not rows:
        raise ValueError("没有匹配的真实帧")
    if any(a["serial"] >= b["serial"] for a, b in zip(rows, rows[1:])):
        raise ValueError("重复或乱序的提交回执")
    r = rows[-1]
    count = len(rows)
    steps = {name for row in rows for name in row["steps_ms"]}
    submit = [row.get("submitted_us", 0) for row in rows]
    seconds = (submit[-1]-submit[0])*1e-6
    versions = {tuple(str(row.get(k)) for k in ("revision", "world", "quality", "query", "denoise", "taa", "debug", "sr", "fg",
                                              "hdr", "internal", "output", "tiles")) for row in rows}
    summary = {
        "samples": count, "range": [rows[0]["serial"], r["serial"]], "configurations": len(versions),
        "last": {k: r[k] for k in ("revision", "look", "exposure", "world", "quality", "query", "denoise", "taa", "debug", "hdr",
                                    "sr", "fg", "fg_active", "internal", "output", "tiles") if k in r},
        "timing_ms": {k: percentiles(row[k] for row in rows if row[k] >= 0)
                      for k in ("gpu_ms", "cpu_ms", "scene_cpu_ms", "scene_gpu_ms", "plan_ms",
                                "wait_ms", "pacing_ms", "interop_submit_ms", "present_ms")
                      if k in r and any(row[k] >= 0 for row in rows)},
        "steps_ms": {name: percentiles(row["steps_ms"][name] for row in rows if name in row["steps_ms"])
                     for name in sorted(steps)},
        "peak_bytes": {k: max(row[k] for row in rows) for k in
                       ("device_bytes", "pool_peak", "as_bytes", "scratch", "extension_imports", "extension_private")
                       if k in r},
        "bytes_per_frame": percentiles(row["upload"] for row in rows),
        "totals": {k: sum(row[k] for row in rows) for k in
                   ("builds", "updates", "refits", "tlas_builds", "fg_active", "presented", "generated") if k in r},
        "reset_reasons": dict(Counter(row.get("reset", "unknown") for row in rows if not row["history"])),
        "missing": r["serial"]-rows[0]["serial"]+1-count,
        "interop": {k: r[k] for k in ("external_submits", "external_waits", "graph_submits", "modules",
                                      "pass_instances") if k in r},
        "history_resets": sum(not row["history"] for row in rows),
        "eyes": [],
    }
    if seconds > 0 and count > 1 and not summary["missing"]:
        summary["submit_intervals_ms"] = percentiles((b-a)/1000 for a, b in zip(submit, submit[1:]))
        summary["render_fps"] = round((count-1)/seconds, 2)
        if summary["totals"]["presented"]:
            summary["present_fps"] = round(sum(row["presented"] for row in rows[1:])/seconds, 2)
    for i in (0, 8):
        labels = ["pixels", "sun", "lamp", "diffuse", "specular", "hits", "temporal", "groups"]
        eye = {k: round(sum(row["counts"][i+j] for row in rows)/count, 2) for j, k in enumerate(labels)}
        if eye["pixels"]:
            eye["rays_per_pixel"] = round(sum(eye[k] for k in labels[1:5])/eye["pixels"], 3)
        summary["eyes"].append(eye)
    return summary


def show(data, limit):
    print("真实帧", data["samples"], "提交序号", *data["range"], "组态", data["configurations"])
    print(data["last"])
    print("渲染帧/秒", data.get("render_fps", "—"), "呈现帧/秒", data.get("present_fps", "—"))
    print("历史重置", data["history_resets"], "合计", data["totals"])
    if data["reset_reasons"]:
        print("失效原因", data["reset_reasons"])
    if data["missing"]:
        print("区间缺少回执", data["missing"], "不换算帧率")
    if data["configurations"] > 1:
        print("区间包含多组设置，可用 --revision 分开查看")
    if data["interop"].get("modules"):
        print("最新一帧所在图的累计提交", data["interop"])
    print("峰值 MiB", {k: round(v/(1 << 20), 2) for k, v in data["peak_bytes"].items()})
    for i, eye in enumerate(data["eyes"]):
        if eye["pixels"]:
            print("眼", i, "逐帧平均", eye)
    if not data["eyes"][0]["pixels"] and not data["eyes"][1]["pixels"]:
        print("没有可见像素计数。可打开 MW_NATIVE_COUNTERS 核对。")
    print(f"{'毫秒':20s}     P50       P95       P99")
    def line(key, values):
        print(f"{key:21s}" + "".join(f"{v:10.3f}" for v in values))
    for k, values in data["timing_ms"].items():
        line(k, values)
    if "submit_intervals_ms" in data:
        line("submit_intervals", data["submit_intervals_ms"])
    print("按 P95 排列的图步骤")
    for k, values in sorted(data["steps_ms"].items(), key=lambda p: -p[1][1])[:limit]:
        line(k, values)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("detail", type=Path, help="MW_NATIVE_DETAIL 写出的 JSONL")
    p.add_argument("--skip", type=int, default=0, help="跳过开头的真实帧")
    p.add_argument("--last", type=int, help="只分析末尾的 N 帧")
    p.add_argument("--all", action="store_true", help="包括标题和装载界面")
    p.add_argument("--revision", type=int, help="只分析指定的开发配置代次")
    p.add_argument("--top", type=int, default=8)
    p.add_argument("--json", action="store_true")
    p.add_argument("--follow", action="store_true", help="持续观察最近一批回执")
    args = p.parse_args()
    if args.skip < 0 or (args.last is not None and args.last < 1) or args.top < 1:
        p.error("帧区间或步骤数无效")
    last = args.last or (180 if args.follow else None)
    start = 0
    recent = []
    skip = args.skip
    while True:
        n = 0
        with args.detail.open("rb") as f:
            f.seek(start)
            for line in f:
                if not line.endswith(b"\n"):
                    break
                start += len(line)
                r = json.loads(line)
                if not args.all and not r["frame"]:
                    continue
                if args.revision is not None and r.get("revision", 0) != args.revision:
                    continue
                if skip:
                    skip -= 1
                    continue
                recent.append(r)
                n += 1
        if n or not args.follow:
            if last:
                recent = recent[-last:]
            try:
                result = summarize(recent)
            except ValueError as e:
                p.error(str(e))
            if args.json:
                print(json.dumps(result), flush=True)
            else:
                show(result, args.top)
        if not args.follow:
            return
        time.sleep(1)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
