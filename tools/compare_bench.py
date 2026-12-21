"""在同一台机器上交替测两个版本，判定后者是否退化。

  python3 -B tools/compare_bench.py --base origin/main            当前工作区对比 origin/main
  python3 -B tools/compare_bench.py --base origin/main --only machines_trunk --rounds 8
  python3 -B tools/compare_bench.py --base-file tools/perf-baseline.json   夜间运行用的固定基线
  python3 -B tools/compare_bench.py --self-check                  判定器自检

退出码：0 没有退化，1 有退化，2 自检不符合预期。读法见 docs/guides/scale-bench.md。
"""

import argparse
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_exec  # noqa: E402
import bench_judge  # noqa: E402
import check_scale_slope  # noqa: E402

FORMAT = "mw-game/bench-compare/v1"


class ProbeSide:
    """自检用：同一个示例，按注入的退化方式启动。"""

    def __init__(self, side, kind):
        self.side, self.kind = side, kind

    def launch(self, _case, flags, cpus):
        return self.side.launch("machines_star", [*flags, "--probe", self.kind], cpus)


def self_check(rounds, cpus):
    """原样重跑必须持平，三种已知退化必须被抓出。"""
    side = bench_exec.Side("probe", bench_exec.ROOT, bench_exec.SUITES[:1])
    ok = True
    for kind, want in (("none", None), ("slower", "p50"), ("quadratic", "p99"), ("alloc", "allocs")):
        pair = [ProbeSide(side, "none"), ProbeSide(side, kind)]
        _, rows = bench_judge.measure_pair(pair, "selfcheck_probe", rounds, [], cpus)
        print(bench_judge.render_compare(rows))
        verdicts = [r["metrics"][want]["verdict"] == "slower" for r in rows] if want else [not bench_judge.regressions(rows)]
        print(f"自检 {kind}：{'符合预期' if all(verdicts) else '不符合预期'}", flush=True)
        ok &= all(verdicts)
    return 0 if ok else 2


def measure(args, cpus, reason):
    ref = args.base or json.loads(Path(args.base_file).read_text(encoding="utf-8"))["commit"]
    where = Path(tempfile.mkdtemp(prefix="mw-bench-base-")) / "tree"
    try:
        commit = bench_exec.checkout(ref, where, overlay=not args.base_scenes)
        sides = [bench_exec.Side("base", where), bench_exec.Side("head", bench_exec.ROOT)]
        only = args.only.split(",") if args.only else None
        cases = [c for c in sides[1].cases if c in sides[0].cases and (only is None or c in only)]
        if only and set(only) - set(cases):
            raise SystemExit("没有这些场景：" + "、".join(sorted(set(only) - set(cases))))
        flags = ["--full"] if args.full else []
        rows, curves = [], ([], [])
        for case in cases:
            print(f"测量 {case}（每侧 {args.rounds} 轮）", flush=True)
            pair, found = bench_judge.measure_pair(sides, case, args.rounds, flags, cpus)
            rows += found
            for kept, series in zip(curves, pair, strict=True):
                kept.append(bench_judge.curve_case(series))
    finally:
        bench_exec.drop_checkout(where)
    return {
        "format": FORMAT, "base": commit, "head": bench_exec.git("rev-parse", "HEAD"),
        "head_dirty": bool(bench_exec.git("status", "--porcelain", "--untracked-files=no")),
        "full": args.full, "rounds": args.rounds, "system": bench_exec.machine(cpus, reason),
        "rows": rows, "base_cases": curves[0], "cases": curves[1],
    }


def render(doc):
    system, bad = doc["system"], bench_judge.regressions(doc["rows"])
    pinned = f"绑核 {system['pinned']}" if system["pinned"] else f"未绑核（{system['unpinned_reason']}）"
    slopes = [check_scale_slope.summarize(c) for c in doc["cases"]]
    return "\n\n".join([
        "# 性能对比", f"基线 `{doc['base'][:12]}`，当前 `{doc['head'][:12]}`{'（含未提交改动）' if doc['head_dirty'] else ''}，"
        f"每侧 {doc['rounds']} 轮，{pinned}，{system['cpu']}，{system['rustc']}。",
        "判定：" + ("**退化** " + "；".join(bad) if bad else "没有退化。"),
        bench_judge.render_compare(doc["rows"]), "## 当前版本的分布", bench_judge.render_curve(doc["cases"]),
        "## 规模斜率", check_scale_slope.render(slopes),
    ]) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    side = parser.add_mutually_exclusive_group(required=True)
    side.add_argument("--base", help="基线提交、分支或标签")
    side.add_argument("--base-file", help="基线文件，取其中的 commit")
    side.add_argument("--self-check", action="store_true", help="用注入的已知退化检查判定器")
    parser.add_argument("--rounds", type=int, default=5, help="每侧启动次数，至少 4")
    parser.add_argument("--only", help="只测这些场景，逗号分隔")
    parser.add_argument("--full", action="store_true", help="追加更高规模档")
    parser.add_argument("--pin", default="auto", help="auto、off 或核列表（多线程场景用，如 0-3）")
    parser.add_argument("--base-scenes", action="store_true", help="基线用它自己的场景源码，不换成当前版本的")
    parser.add_argument("--out-dir", default="target/bench-compare")
    args = parser.parse_args(argv)
    if args.rounds < 4:
        parser.error("每侧少于 4 轮时置换检验达不到显著")
    cpus, reason = bench_exec.pick_cpus(args.pin)
    if args.self_check:
        return self_check(args.rounds, cpus)
    doc = measure(args, cpus, reason)
    out = bench_exec.ROOT / args.out_dir
    out.mkdir(parents=True, exist_ok=True)
    (out / "compare.json").write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
    (out / "report.md").write_text(render(doc), encoding="utf-8")
    print(render(doc))
    print(f"报告目录：{out}")
    return 1 if bench_judge.regressions(doc["rows"]) else 0


if __name__ == "__main__":
    sys.exit(main())
