"""超大工厂性能基准：固定的工厂，量模拟、帧、内存、存读档和联机流量。

  python3 -B tools/factory_bench.py                      三档各量三次，报告在 target/factory-bench/
  python3 -B tools/factory_bench.py --frames             另外量每帧耗时（要能开图形设备）
  python3 -B tools/factory_bench.py --record             结果追加进 docs/perf/ 的历史记录
  python3 -B tools/factory_bench.py --bisect 旧提交 新提交 --metric 10000:sim_ms.p50
                                                         找出是哪次合并让这一项变慢

不进 PR 检查。读法见 docs/guides/factory-bench.md。
"""

import argparse
import datetime
import json
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import factory_report  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
EXE = ".exe" if os.name == "nt" else ""


def sh(cmd, cwd=ROOT, env=None, capture=False):
    print("+", " ".join(map(str, cmd)), flush=True)
    done = subprocess.run([str(c) for c in cmd], cwd=cwd, env=env, check=True,
                          stdout=subprocess.PIPE if capture else None, text=True, encoding="utf-8")
    return done.stdout


def git(*args, cwd=ROOT):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True,
                          text=True, encoding="utf-8").stdout.strip()


def commit_label():
    """记主干上的提交：分支上的提交合并后就找不到了，二分要从主干起步。"""
    head = git("rev-parse", "HEAD")
    try:
        base = git("merge-base", "HEAD", "origin/main")
    except subprocess.CalledProcessError:
        base = head
    clean = base == head and not git("status", "--porcelain", "--untracked-files=no")
    return base if clean else base + "+改动"


def build(root, frames):
    client = root / "client"
    sh(["cargo", "build", "--release", "--locked", "-p", "mw-net-glue", "--features", "headless",
        "--example", "factory_bench"], cwd=client)
    if frames:
        sh(["cargo", "build", "--release", "--locked", "-p", "mw-desktop"], cwd=client)
    target = Path(os.environ.get("CARGO_TARGET_DIR") or client / "target").resolve()
    return target / "release" / "examples" / f"factory_bench{EXE}", target / "release" / f"mw-game{EXE}"


def last_json(text):
    return json.loads(text.strip().splitlines()[-1])


def frame_run(game, world, camera, out):
    env = dict(os.environ, MW_BENCH_WORLD=str(world), MW_BENCH_AT=",".join(map(str, camera)),
               MW_BENCH_ROUNDS="1")
    # 没有显卡时一帧要几百毫秒，默认帧数跑不完。
    env.setdefault("MW_BENCH_FRAMES", "60")
    sh([game, "--frame-bench", out], env=env, capture=True)
    return factory_report.parse_frames((out / "frame-bench.md").read_text(encoding="utf-8"))


def measure(root, out, sizes, args):
    """生成每一档的工厂，各在存档副本上量 `args.runs` 次。"""
    bench, game = build(root, args.frames)
    results = {}
    for n in sizes:
        work = out / str(n)
        shutil.rmtree(work, ignore_errors=True)
        work.mkdir(parents=True)
        world = work / "world"
        made = last_json(sh([bench, "--generate", "--machines", n, "--seed", args.seed, "--dir", world],
                            capture=True))
        print(f"{n} 台：布置用时 {made['build_s']:.0f} 秒", flush=True)
        results[str(n)] = []
        for i in range(args.runs):
            copy = work / f"run{i}"
            shutil.copytree(world, copy)
            one = last_json(sh([bench, "--machines", n, "--dir", copy, "--ticks", args.ticks,
                                "--warmup", args.warmup], capture=True))
            if args.frames:
                shutil.rmtree(copy)
                shutil.copytree(world, copy)
                one.update(frame_run(game, copy, made["camera"], work / f"frames{i}"))
            shutil.rmtree(copy)
            results[str(n)].append(one)
    return results


def host_label(args):
    return args.host or f"{platform.system()}-{os.cpu_count()}线程"


def bisect(args, out):
    """在主干的首个父提交链上二分，找第一个超过幅度的提交。"""
    base, head = args.bisect
    size, key = args.metric.split(":")
    limit = next(m[3] for m in factory_report.METRICS if m[0] == key)
    commits = git("rev-list", "--first-parent", "--reverse", f"{base}..{head}").split()
    if not commits:
        raise SystemExit("两个提交之间没有可查的合并")
    tree = out / "bisect-tree"
    if not tree.exists():
        git("worktree", "add", "--detach", str(tree), base)
    args.frames = key.startswith("frame_")

    def value(commit):
        git("checkout", "--detach", commit, cwd=tree)
        if not (tree / "client/glue/examples/factory_bench").exists():
            raise SystemExit(f"{commit[:9]} 还没有这套基准，起点要晚一些")
        runs = measure(tree, out / "bisect-runs", [int(size)], args)[size]
        return factory_report.ranges(runs)[key]

    best = value(git("rev-parse", base))
    low, high = 0, len(commits) - 1
    if value(commits[high])[0] <= best[1] * (1 + limit):
        print("新提交没有超过幅度，不用二分")
        return 0
    while low < high:
        mid = (low + high) // 2
        if value(commits[mid])[0] > best[1] * (1 + limit):
            high = mid
        else:
            low = mid + 1
    print("变慢始于：", git("log", "-1", "--format=%h %s", commits[low]))
    return 1


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sizes", default="1000,10000,100000")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--ticks", type=int, default=400)
    parser.add_argument("--warmup", type=int, default=300)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--frames", action="store_true", help="量每帧耗时")
    parser.add_argument("--record", action="store_true", help="写进历史记录")
    parser.add_argument("--host", help="这台机器在记录里的名字，只和同名的记录比")
    parser.add_argument("--note", help="随记录写一句这次测的是什么")
    parser.add_argument("--out-dir", default="target/factory-bench")
    parser.add_argument("--bisect", nargs=2, metavar=("旧提交", "新提交"))
    parser.add_argument("--metric", default="10000:sim_ms.p50", help="规模:指标键")
    args = parser.parse_args(argv)
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    out = (ROOT / args.out_dir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    if args.bisect:
        return bisect(args, out)

    results = measure(ROOT, out, [int(n) for n in args.sizes.split(",")], args)
    row = {
        "date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d"),
        "commit": commit_label(), "host": host_label(args), "runs": args.runs,
        "sizes": {n: factory_report.ranges(r) for n, r in results.items()},
    }
    if args.note:
        row["note"] = args.note
    (out / "results.json").write_text(json.dumps({"row": row, "runs": results}, ensure_ascii=False, indent=1),
                                      encoding="utf-8")
    history_path = ROOT / "docs/perf/factory-bench.jsonl"
    history = [json.loads(x) for x in history_path.read_text(encoding="utf-8").splitlines()] \
        if history_path.exists() else []
    old = factory_report.previous(history, row)
    slower = factory_report.regressions(old, row) if old else []
    text = factory_report.table(row)
    for r in slower:
        text += f"\n\n变慢：{r['size']} 台 {r['title']} {r['before']} → {r['after']}"
    if slower:
        since = old["commit"].removesuffix("+改动")
        merges = git("log", "--first-parent", "--format=- %h %s", f"{since}..HEAD")
        worst = slower[0]
        text += (f"\n\n上次记录之后的合并：\n{merges}\n\n定位：python3 -B tools/factory_bench.py "
                 f"--bisect {since[:9]} HEAD --metric {worst['size']}:{worst['key']}")
    (out / "report.md").write_text(text + "\n", encoding="utf-8")
    print(text)
    if args.record:
        history.append(row)
        history_path.parent.mkdir(parents=True, exist_ok=True)
        with history_path.open("a", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps(row, ensure_ascii=False) + "\n")
        (history_path.parent / "factory-bench.md").write_text(
            factory_report.document(history), encoding="utf-8", newline="\n")
    print(f"报告目录：{out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
