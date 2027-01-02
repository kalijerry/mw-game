"""同存档、同机位、固定视觉步长的分项对照。计数验收与常规计时分开运行。"""
import argparse
import json
from pathlib import Path
import statistics
import sys

import measure

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from profile_lighting import load, percentiles, summarize

CASES = {
    "base": {"PACK": "base"},
    "raster": {"RAYQUERY": 0, "DENOISE": 0},
    "raw": {"DENOISE": 0},
    "filtered": {},
    "lite": {"QUALITY": 0, "DENOISE": 0},
    "economy": {"QUALITY": 2},
    "high": {"QUALITY": 4},
    "ultra": {"QUALITY": 5},
    "scaled": {"SCALE": 67},
    "sr": {"SR": 1},
    "large": {"SIZE": "2560x1440"},
    "pair": {"SIZE": "3840x1080", "STEREO": 1},
    "lens": {"SIZE": "3840x1080", "STEREO": 1, "MASK": "lens"},
    "turn": {"TURN": 90},
}


def one(args, name, trial):
    variant = CASES[name]
    case = f"{name}-{trial}"
    folder = args.out / case
    n = args.samples
    area = slice(args.warmup, args.warmup+n)
    # 末尾保留几个额外帧收集先前的 GPU 回执，PNG 读回不在采样区间。
    env = {"SIZE": "1920x1080", "PACK": "advanced", "QUALITY": 3,
           "STEPS": n+4, "WARMUP": args.warmup, "FG": 0, "COUNTERS": int(args.counters),
           "METRICS": folder/"native.csv", "DETAIL": folder/"detail.jsonl", **variant}
    wall = measure.launch(case, args, ["--backend=native", "--snapshot", folder/"result.png"],
                          MW_VISTA=args.vista, MW_VIEW=args.view,
                          **{"MW_NATIVE_"+k: v for k, v in env.items()})
    assert (folder/"result.png").stat().st_size > 0
    all_rows = [r for r in measure.rows(folder/"native.csv") if r["rendered"]]
    assert len(all_rows) == args.warmup+n+4 and all(r["errors"] == 0 for r in all_rows)
    drawn = all_rows[area]
    assert all(not r["static_bytes"] and not r["plan_ms"] for r in drawn)
    summary = dict(wall_ms=wall, chunks=int(drawn[0]["resident"]), size=env["SIZE"],
                   cpu_ms=percentiles(r["submit_ms"] for r in drawn),
                   wait_ms=percentiles(r["wait_ms"] for r in drawn),
                   upload=percentiles(r["upload_bytes"] for r in drawn),
                   device_peak=max(r["device_bytes"] for r in drawn))
    if name == "base":
        assert not (folder/"detail.jsonl").exists()
        serials = {r["serial"] for r in drawn}
        done = {r["gpu_serial"]: r for r in all_rows if r["gpu_serial"] in serials}
        # 基础图只在下一张 CPU 回执中报告最后完成的 GPU 帧，一帧至多计入一次。
        assert len(done) >= n//2, len(done)
        summary.update(gpu_ms=percentiles(r["gpu_ms"] for r in done.values()), gpu_count=len(done))
        summary["steps_ms"] = {k: percentiles(r[k] for r in done.values()) for k in
                               "visibility visibleTiles sunlight sky terrain transparent hand interface".split()}
    else:
        detail = load(folder/"detail.jsonl")
        assert len(detail) == len(all_rows)
        assert all(a["serial"] == b["serial"] for a, b in zip(detail, all_rows))
        assert all(not r["fg"] and r["sr"] == (name == "sr") for r in detail)
        assert all(r["query"] == (name not in ("raster", "lite")) for r in detail)
        assert all(not r["builds"] and not r["updates"] and not r["refits"] for r in detail[area])
        if args.counters:
            for row in detail[area]:
                for eye in (0, 1):
                    i = eye*8
                    assert row["counts"][i+7] == row["tiles"][eye]
                    assert row["counts"][i+6] == row["counts"][i]*row["denoise"]
        first = {k: detail[0][k] for k in ("builds", "scene_cpu_ms", "scene_gpu_ms", "as_bytes", "scratch")}
        more = summarize(detail[area])
        assert more["configurations"] == 1 and more["history_resets"] == 0
        summary.update(first=first, gpu_ms=more["timing_ms"]["gpu_ms"], gpu_count=n,
                       steps_ms=more["steps_ms"], details=more)
    print(case, "GPU", summary["gpu_ms"], "CPU", summary["cpu_ms"], "MiB",
          round(summary["device_peak"]/(1 << 20), 1), flush=True)
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--vista", type=Path, required=True, help="景观存档目录，只读副本")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--cases", nargs="+", choices=CASES, default=list(CASES)[:4])
    parser.add_argument("--samples", type=int, default=120)
    parser.add_argument("--warmup", type=int, default=32)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--view", default="7,4")
    parser.add_argument("--counters", action="store_true")
    parser.add_argument("--timeout", type=int, default=300)
    args = parser.parse_args()
    if not (4 <= args.samples <= 9996 and 4 <= args.warmup <= 10000 and args.repeats > 0):
        parser.error("采样、预热或复跑数越界")
    args.exe = args.exe.resolve(strict=True)
    args.vista = args.vista.resolve(strict=True)
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    results = {k: [] for k in args.cases}
    config = dict(vista=args.vista.name, radius=args.view, counters=args.counters, pack_size=16,
                  warmup=args.warmup, n=args.samples, exe=measure.digest(args.exe),
                  host=measure.digest(args.exe.parent/"native/mw_native.dll"))
    for i in range(args.repeats):
        for name in args.cases:
            results[name].append(one(args, name, i+1))
            (args.out/"summary.json").write_text(json.dumps(dict(config=config, runs=results), indent=2))
    for name, trials in results.items():
        def median(field):
            return [round(statistics.median(r[field][i] for r in trials), 4) for i in range(3)]
        print("多轮中位", name, "GPU", median("gpu_ms"), "CPU", median("cpu_ms"))


if __name__ == "__main__":
    main()
