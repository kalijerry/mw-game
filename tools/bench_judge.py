"""把两侧多轮样本变成判定与报告。退化要两批独立启动都判出同一方向才算数。"""

import bench_stats as stats
from bench_exec import collect

MARK = {"slower": "**退化**", "faster": "变快", "unsure": "不确定", "same": "持平"}


def curve_case(series):
    """一侧一个场景的统计结果，字段同时供 check_scale_slope.py 读取。"""
    tiers = []
    for n, kept in sorted(series.tiers.items()):
        extra = {k: v for k, v in kept.items() if k not in ("rounds", "setups")}
        tiers.append({"n": n, "setup_ns": min(kept["setups"]), "step": stats.summarize(kept["rounds"]), **extra})
    return {**series.meta, "tiers": tiers}


def compare_case(base, head):
    """逐档比较。工作量不同的档位标明原因，不判耗时。"""
    rows = []
    for n in sorted(base.tiers.keys() | head.tiers.keys()):
        old, new = base.tiers.get(n), head.tiers.get(n)
        row = {"name": (head.meta or base.meta)["name"], "n": n, "metrics": {}, "note": ""}
        rows.append(row)
        if old is None or new is None:
            row["note"] = "只有一侧有此档"
            continue
        if (old["warmup"], old["ticks"]) != (new["warmup"], new["ticks"]):
            row["note"] = "刻数安排不同，不可比"
            continue
        if old["digest"] != new["digest"]:
            row["note"] = "末状态摘要不同：规则或存档格式变了，耗时含工作量变化"
        row["metrics"] = stats.judge_time(old["rounds"], new["rounds"])
        if "allocs_per_step" in old and "allocs_per_step" in new:
            row["metrics"]["allocs"] = stats.judge_allocs(old["allocs_per_step"], new["allocs_per_step"])
    return rows


def confirm(rows, again):
    """第二批的方向与第一批不一致时，把该指标降为不确定。分配次数是确定量，不必复现。"""
    second = {r["n"]: r["metrics"] for r in again}
    for row in rows:
        for name, m in row["metrics"].items():
            if name == "allocs" or m["verdict"] not in ("slower", "faster"):
                continue
            repeat = second.get(row["n"], {}).get(name)
            m["repeat_ratio"] = repeat and repeat["ratio"]
            if not repeat or repeat["verdict"] != m["verdict"]:
                m["verdict"] = "unsure"


def needs_confirm(rows):
    return any(
        m["verdict"] in ("slower", "faster") for r in rows for name, m in r["metrics"].items() if name != "allocs"
    )


def measure_pair(sides, case, rounds, flags, cpus):
    """测一个场景并判定，返回 (两侧 Series, 判定行)。有显著变化时自动另起一批复现。"""
    base, head = collect(sides, case, rounds, flags, cpus)
    rows = compare_case(base, head)
    if needs_confirm(rows):
        print(f"  {case}: 有显著变化，另起一批独立复现", flush=True)
        confirm(rows, compare_case(*collect(sides, case, rounds, [*flags, "--time-only"], cpus)))
    return (base, head), rows


def regressions(rows):
    return [
        f"{r['name']} n={r['n']} {stats.NAMES[k]} ×{m['ratio']:.2f}" if m["ratio"] else f"{r['name']} n={r['n']} {stats.NAMES[k]} 从零增加"
        for r in rows for k, m in r["metrics"].items() if m["verdict"] == "slower"
    ]


def _cell(name, m):
    if m is None:
        return "-"
    scale, unit = (1, "") if name == "allocs" else (1e6, "ms")
    ratio = f"×{m['ratio']:.3f}" if m["ratio"] is not None else "×-"
    text = f"{m['base'] / scale:.3f}→{m['head'] / scale:.3f}{unit} {ratio}"
    return text if m["verdict"] == "same" else f"{text} {MARK[m['verdict']]}"


def render_compare(rows):
    names = ("allocs", "mean", "p50", "p99")
    lines = ["| 子系统 | 规模 | " + " | ".join(stats.NAMES[n] for n in names) + " | 备注 |", "| --- " * 7 + "|"]
    for r in rows:
        cells = [_cell(n, r["metrics"].get(n)) for n in names]
        lines.append("| " + " | ".join([r["name"], str(r["n"]), *cells, r["note"]]) + " |")
    return "\n".join(lines)


def render_curve(cases):
    lines = ["| 子系统 | 规模 | P50 | P99 | P99 离散 | 原始 P99 | 原始 P999 | 最大 | 抖动 | 分配/刻 |", "| --- " * 10 + "|"]
    ms = lambda v: "-" if v is None else f"{v / 1e6:.3f}ms"  # noqa: E731
    for c in cases:
        for t in c["tiers"]:
            s, spread = t["step"], t["step"]["spread"]["p99"]
            cells = [c["name"], str(t["n"]), ms(s["median_ns"]), ms(s["p99_ns"])]
            cells += ["-" if spread is None else f"±{spread:.1%}", ms(s["raw_p99_ns"]), ms(s["raw_p999_ns"])]
            cells += [ms(s["max_ns"]), ms(s["jitter_ns"]), f"{t.get('allocs_per_step', 0):.1f}"]
            lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines)
