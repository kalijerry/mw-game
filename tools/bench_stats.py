"""性能基准的统计与回归判定。只处理数字，不启动进程、不读文件。

术语：一“轮”是一次进程启动测得的逐刻耗时。场景由固定种子生成，第 i 刻的工作量
在各轮完全相同，所以可以逐刻对齐：对每一刻取各轮最小值，得到“去噪曲线”。机器
干扰只会让某一刻变慢，不会变快，最小值因此去掉干扰，而场景自身的尖峰每轮都在，
会保留下来。P50、P99、均值都从去噪曲线取；P999 与最大值取自全部原始样本，噪声大，
只展示、不参与判定。
"""

import math
from itertools import combinations
from statistics import median

METRICS = ("mean", "p50", "p99")
NAMES = {"mean": "均值", "p50": "P50", "p99": "P99", "allocs": "分配次数"}
# 相对变化低于下限不判，依据是同一提交重复运行的实测误差，见 docs/guides/scale-bench.md。
FLOOR = {"mean": 0.05, "p50": 0.05, "p99": 0.10}
# 绝对变化低于此值（纳秒）不判：几十纳秒的空转刻，相对变化没有意义。
MIN_DELTA_NS = 2_000
# 单轮置换检验的显著性上限。报退化还要另起一批进程独立复现一次，见 bench_judge.py。
ALPHA = 0.05
ALLOC_FLOOR = 0.01
MIN_ALLOC_DELTA = 1.0


def percentile(values, per_mille):
    """最近秩分位数，不插值。"""
    ordered = sorted(values)
    return ordered[max(math.ceil(len(ordered) * per_mille / 1000), 1) - 1]


def denoise(rounds):
    """逐刻取各轮最小值。各轮刻数必须相同。"""
    return [min(tick) for tick in zip(*rounds, strict=True)]


def metrics(ticks):
    return {
        "mean": sum(ticks) / len(ticks),
        "p50": percentile(ticks, 500),
        "p99": percentile(ticks, 990),
    }


def spread(rounds):
    """离散度：每次去掉一轮重算去噪指标，取相对全体结果的最大偏差。"""
    if len(rounds) < 2:
        return {m: None for m in METRICS}
    full = metrics(denoise(rounds))
    parts = [metrics(denoise(c)) for c in combinations(rounds, len(rounds) - 1)]
    return {m: max(abs(p[m] / full[m] - 1) for p in parts) if full[m] else 0.0 for m in METRICS}


def summarize(rounds):
    """一档的统计摘要（纳秒）。"""
    raw = [ns for r in rounds for ns in r]
    clean = metrics(denoise(rounds))
    return {
        "rounds": len(rounds),
        "ticks": len(rounds[0]),
        "median_ns": clean["p50"],
        "mean_ns": clean["mean"],
        "p99_ns": clean["p99"],
        "raw_p99_ns": percentile(raw, 990),
        "raw_p999_ns": percentile(raw, 999) if len(raw) >= 1000 else None,
        "max_ns": max(raw),
        "jitter_ns": median(abs(ns - median(t)) for t in zip(*rounds) for ns in t),
        "spread": spread(rounds),
    }


def permutation_p(base, head, metric):
    """把两侧各轮打乱重分，返回“增幅与实测同样大”的分法所占比例。

    机器状态会让整轮偏快或偏慢（内存布局、邻居负载）。若只是某一侧碰巧抽中快轮，
    许多分法能得到同样大的比值，p 会很大；真实退化时实测分法几乎是最极端的。
    """
    pool = base + head
    ids = range(len(pool))

    def ratio(chosen):
        rest = [pool[i] for i in ids if i not in chosen]
        low = metrics(denoise([pool[i] for i in chosen]))[metric]
        return metrics(denoise(rest))[metric] / max(low, 1)

    seen = ratio(frozenset(range(len(base))))
    splits = [ratio(frozenset(c)) for c in combinations(ids, len(base))]
    # 达到实测增幅九成就算同样大，否则微小噪声会把一串并列的分法排出先后，低估 p。
    return sum(r - 1 >= 0.9 * (seen - 1) for r in splits) / len(splits)


def judge_time(base, head):
    """逐指标比较两侧各轮，返回 {指标: {base, head, ratio, p, verdict}}。

    verdict 为 same、slower、faster 或 unsure（变化超过下限但不显著）。
    """
    before, after = metrics(denoise(base)), metrics(denoise(head))
    out = {}
    for m in METRICS:
        old, new = before[m], after[m]
        row = {"base": old, "head": new, "ratio": new / max(old, 1), "p": None, "verdict": "same"}
        high, low = max(old, new), max(min(old, new), 1)
        if high / low - 1 > FLOOR[m] and high - low > MIN_DELTA_NS:
            slower = new > old
            row["p"] = permutation_p(base, head, m) if slower else permutation_p(head, base, m)
            row["verdict"] = ("slower" if slower else "faster") if row["p"] <= ALPHA else "unsure"
        out[m] = row
    return out


def judge_allocs(old, new):
    """分配次数是确定量，不做显著性检验，只看相对与绝对变化。"""
    verdict = "same"
    if abs(new - old) >= MIN_ALLOC_DELTA and abs(new - old) > ALLOC_FLOOR * old:
        verdict = "slower" if new > old else "faster"
    return {"base": old, "head": new, "ratio": new / old if old else None, "p": None, "verdict": verdict}
