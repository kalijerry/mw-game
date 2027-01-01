"""同一场景录制下分别测 CPU 提交、同步 GPU 时间和稳态转头。只读用户给出的录制。"""
import argparse
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import time

CLIENT = Path(__file__).resolve().parents[2]


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def rows(path):
    with path.open(encoding="utf8", newline="") as stream:
        return [{k: float(v) for k, v in row.items()} for row in csv.DictReader(stream)]


def stats(values):
    values = sorted(values)
    assert values and all(math.isfinite(v) and v >= 0 for v in values)
    return {"n": len(values),
            "p50": round(values[math.ceil(len(values)*.50)-1], 6),
            "p99": round(values[math.ceil(len(values)*.99)-1], 6)}


def columns(data, names):
    return {k: stats(r[k] for r in data) for k in names.split()}


def launch(case, args, flags, **env):
    folder = args.out / case
    folder.mkdir()
    options = {k: v for k, v in os.environ.items() if not k.upper().startswith("MW_")}
    options.update(MW_SAVE_DIR=str(folder / "save"), MW_PROBE_DIR=str(folder / "probe"),
                   MW_PACK_SIZE="16", MW_NATIVE_VALIDATE="0", MW_NATIVE_COUNTERS="0")
    options.update({k: str(v) for k, v in env.items()})
    start = time.monotonic()
    subprocess.run([args.exe, *flags], env=options, check=True, cwd=CLIENT, timeout=args.timeout)
    return round((time.monotonic()-start)*1000, 3)


def diagnostics(native, data, area):
    # 计数版额外执行时间戳、原子累加和 16 字节回读。用完成的提交号对齐到录制行。
    done = {r["gpu_serial"]: r for r in native if r["gpu_serial"] > 0}
    measured = []
    for r, cpu in zip(native[area], data[area]):
        result = done[r["serial"]]
        assert result["gpu_frame"] == r["frame"] and result["gpu_world"] == r["world"]
        assert result["gpu_ms"] == cpu["gpu_ms"]
        assert result["left_groups"] == r["left_tiles"] and result["right_groups"] == r["right_tiles"]
        measured.append(result)
    steps = "visibility visibleTiles sunlight sky terrain transparent hand interface"
    report = columns(measured, steps)
    assert report["visibleTiles"]["p50"] > 0
    report["sum_ms"] = stats(sum(r[k] for k in steps.split()) for r in measured)
    return report


def replay(args, backend, eyes, lens, sync, inspect=False):
    mode = "inspect" if inspect else "sync" if sync else "queue"
    name = backend + ("_dual" if eyes == 2 else "") + ("_mask" if lens else "")
    case = name + "_" + mode
    folder = args.out / case
    wall = launch(case, args, ["--backend="+backend, "--scene-replay", args.tape],
                  MW_NATIVE_COUNTERS=int(inspect), MW_NATIVE_STEREO=eyes-1, MW_NATIVE_MASK="lens" if lens else "",
                  MW_REPLAY_PASSES=args.passes, MW_NATIVE_TURNS=args.turns, MW_REPLAY_SYNC=int(sync),
                  MW_NATIVE_METRICS=folder / "native.csv", MW_REPLAY_METRICS=folder / "cpu.csv")
    data = rows(folder / "cpu.csv")
    frames, rest = divmod(len(data) - args.turns, args.passes)
    assert frames and not rest
    moving = slice(frames, args.passes * frames)
    steady = slice(args.passes * frames + 3, None)
    report = {"process_ms": wall, "per_pass": frames, "first_draw_ms": data[0]["draw_ms"]}
    if sync:
        report["device_peak_bytes"] = int(max(r["device_bytes"] for r in data))
    native = rows(folder / "native.csv") if backend == "native" else None
    if native is not None:
        assert len(native) == len(data)
        for row, cpu in zip(native, data):
            assert row["rendered"] and not row["errors"]
            assert row["frame"] == cpu["frame"] and row["world"] == cpu["world"]
        assert all(r["static_bytes"] == 0 for r in native[-args.turns:])
        report["turn_static_bytes"] = int(sum(r["static_bytes"] for r in native[-args.turns:]))
        report["turn_upload_max"] = int(max(r["upload_bytes"] for r in native[steady]))
        last = native[-1]
        report["visible_tiles"] = [int(last["left_tiles"]), int(last["right_tiles"])]
    for test, area in [("recording", moving), ("turn", steady)]:
        block = data[area]
        rec = columns(block, "apply_ms draw_ms")
        rec["cpu_ms"] = stats(r["apply_ms"] + r["draw_ms"] for r in block)
        if sync:
            rec.update(columns(block, "gpu_ms wait_ms"))
        if native is not None:
            group = native[area]
            rec.update(columns(group, "pack_ms scene_ms hud_ms upload_ms wait_ms graph_ms submit_ms plan_ms")
                       if not sync else columns(group, "upload_ms graph_ms"))
            # CPU 打包、实例整理、界面和 C 边界内复制互不重叠。提交总时间另计。
            rec["bridge_ms"] = stats(sum(r[k] for k in ("pack_ms", "scene_ms", "hud_ms", "upload_ms"))
                                     for r in group)
            if inspect:
                # 最后一帧的回执由退出时领取，没有下一条 CSV 行。
                cut = area if area.stop else slice(area.start, -1)
                rec["steps_ms"] = diagnostics(native, data, cut)
        report[test] = rec
    print(case, "CPU", report["recording"]["cpu_ms"], "GPU", report["recording"].get("gpu_ms"))
    keys = [(r["world"], r["frame"], r["width"], r["height"]) for r in data]
    return case, report, keys


def reference(args, sha, keys):
    root = args.reference
    lock = json.loads((root / "build-lock.json").read_text(encoding="utf8"))
    assert lock["sha256"][args.tape.name] == sha
    path = root / "final-timing/timing-4-no_rt.json"
    sample = json.loads(path.read_text(encoding="utf8"))["replay"]
    assert not sample["rt"] and sample["views"] == 1
    frames = (len(keys)-args.turns)//args.passes
    assert all(k[2:] == (sample["width"], sample["height"]) for k in keys)
    assert len(sample["frames"]) == frames * args.passes
    assert [r["frame"] for r in sample["frames"]] == [k[1] for k in keys[:frames]]*args.passes
    record = columns(sample["frames"][frames:], "applyMs packMs recordSubmitMs waitMs frameCpuMs shaderGpuMs gpuMs")
    return {"renderer": lock["renderer"], "sha256": digest(path), "recording": record,
            "device_peak_bytes": sample["vmaPeakBytes"]}


def desktop(args, backend):
    case = backend+"_desktop"
    folder = args.out / case
    dst, md = folder / "report.json", folder / "report.md"
    flags = ["--backend="+backend, "--bench", "--mode", "desktop", "--threads", "4",
             "--seed", "2026", "--radius", "2", "--radius-v", "2", "--cache", "both",
             "--runs", str(args.desktop), "--resolution", "1440x900", "--timeout-secs", "120",
             "--out", dst, "--md", md]
    elapsed = launch(case, args, flags)
    data = json.loads(dst.read_text(encoding="utf8"))
    assert data["resolution"] == "1440x900"
    for s in data["scenarios"]:
        assert not s["failures"] and s["persisted_ok"] == s["persisted_total"], s
    text = md.read_text(encoding="utf8")
    assert ("native-vulkan" in text) == (backend == "native")
    return {"process_ms": elapsed, "cold_and_warm": data["scenarios"], "timing": text.splitlines()[-3:]}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True, type=Path)
    parser.add_argument("--tape", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--passes", type=int, default=6)
    parser.add_argument("--turns", type=int, default=720)
    parser.add_argument("--desktop", type=int, default=0, help="另外测量真实窗口的轮数")
    parser.add_argument("--inspect", action="store_true", help="额外跑计数版，按 GPU 回执核对分块和分项时间")
    parser.add_argument("--timeout", type=float, default=600)
    args = parser.parse_args()
    if not __debug__ or args.passes < 2 or args.turns < 5 or args.desktop < 0:
        parser.error("请保留断言，至少两遍回放、五帧转头")
    args.exe, args.tape, args.out = args.exe.resolve(), args.tape.resolve(), args.out.resolve()
    sha = digest(args.tape)
    args.out.mkdir(parents=True)
    summary = {"tape_sha256": sha, "exe_sha256": digest(args.exe),
               "passes": args.passes, "turns": args.turns}
    track = None
    for sync in (False, True):
        for options in [("auto", 1, False), ("native", 1, False), ("native", 2, False), ("native", 2, True)]:
            name, result, keys = replay(args, *options, sync)
            if track is None:
                track = keys
            assert track == keys
            summary[name] = result
    if args.inspect:
        for eyes, lens in [(1, False), (2, False), (2, True)]:
            name, result, keys = replay(args, "native", eyes, lens, True, inspect=True)
            assert track == keys
            summary[name] = result
    if args.reference:
        summary["standalone"] = reference(args, sha, track)
    output = args.out / "summary.json"
    output.write_text(json.dumps(summary, indent=2), encoding="utf8")
    if args.desktop:
        for backend in ("auto", "native"):
            summary[backend+"_desktop"] = desktop(args, backend)
        output.write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf8")
    print(output)


if __name__ == "__main__":
    main()
