"""核对本次混合工厂样本的工业状态，通过后再报告跨线程耗时。"""

import json
import re

THREADS = (1, 2, 4, 8)
STEPS = 100
FILES = {True: "mixed-factory.json", False: "mixed-factory-no-storage.json"}
REPORT = "mixed-factory.md"


def indexed(rows, key, expected):
    """不依赖输入顺序，也不允许把重复档悄悄覆盖。"""
    result = {row[key]: row for row in rows}
    if len(result) != len(rows) or result.keys() != set(expected):
        raise ValueError(f"{key} 档位缺失、重复或多余，期望 {expected}，实际 {[r[key] for r in rows]}")
    return result


def checked_runs(tier):
    runs = indexed(tier["runs"], "threads", THREADS)
    first = runs[1]
    if not re.fullmatch("[0-9a-f]{16}", first["digest"]):
        raise ValueError("无效的存档域摘要")
    for threads, run in runs.items():
        for field in ("digest", "worked", "in_transit", "delivered"):
            if first[field] != run[field]:
                raise ValueError(f"n={tier['n']} 的 {threads} 线程与单线程 {field} 不同"
                                 f"（{run[field]} 与 {first[field]}）")
        total = run["phases"]["total"]
        if not 0 < total["median_ns"] <= total["p99_ns"]:
            raise ValueError(f"n={tier['n']} 的 {threads} 线程整步耗时无效")
    return runs


def section(doc, storage, sizes):
    if doc["format"] != "mw-game/mixed-factory/v1" or doc["storage"] is not storage or doc["steps"] != STEPS:
        raise ValueError("报告格式、储能配置或测量步数不符")
    tiers = indexed(doc["tiers"], "n", sizes)
    lines = ["## " + ("有电池" if storage else "无电池")]
    for n in sizes:
        runs = checked_runs(tiers[n])
        first = runs[1]
        baseline = first["phases"]["total"]["median_ns"]
        lines.extend([
            "", f"### 规模 {n}", "",
            f"各线程状态一致。存档域摘要 `{first['digest']}`，做过活的机器 {first['worked']} 台，"
            f"在途 {first['in_transit']} 件，成品入箱 {first['delivered']} 件。", "",
            "| 线程 | 整步中位数 (ms) | 整步 P99 (ms) | 中位数加速比 | 存活内存净变化 (B) |",
            "| ---: | ---: | ---: | ---: | ---: |",
        ])
        for threads in THREADS:
            run = runs[threads]
            total = run["phases"]["total"]
            median = total["median_ns"]
            lines.append(f"| {threads} | {median / 1e6:.3f} | {total['p99_ns'] / 1e6:.3f} "
                         f"| {baseline / median:.2f}× | {run['live_bytes']:+d} |")
    return "\n".join(lines)


def measure(out, sizes, launch):
    """沿用两次基准运行。失败时保留本轮原始数据，覆盖旧结论。"""
    report = out / REPORT
    report.write_text("# 混合工厂\n\n测量未完成。\n", encoding="utf-8")
    for name in FILES.values():
        (out / name).unlink(missing_ok=True)
    sections, errors = [], []
    for storage, name in FILES.items():
        path = out / name
        flags = ["--sizes", ",".join(map(str, sizes)), "--threads", ",".join(map(str, THREADS)),
                 "--steps", str(STEPS), "--check", "--out", str(path)]
        if not storage:
            flags.append("--no-storage")
        try:
            code = launch(flags)
            if code:
                raise ValueError(f"基准检查失败，退出码 {code}")
            doc = json.loads(path.read_text(encoding="utf-8"))
            sections.append(section(doc, storage, sizes))
        except (OSError, ValueError, KeyError, TypeError) as exc:
            errors.append(f"- {name} 校验失败，{exc}")
    text = ["# 混合工厂", f"每档测量 {STEPS} 步，同一储能配置和规模下以单线程为基准。"]
    text.extend(errors or sections)
    report.write_text("\n\n".join(text) + "\n", encoding="utf-8")
    print(report.read_text(encoding="utf-8"))
    return not errors
