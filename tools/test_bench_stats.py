import json
import random
import re
import unittest
from pathlib import Path

import bench_exec
import bench_judge
import bench_stats as stats

ROOT = Path(__file__).resolve().parent.parent


def rounds(count, scale=1.0, seed=1, ticks=200, spike=5.0):
    """合成多轮样本：每 40 刻一次固有尖峰，叠加只增不减的随机干扰。"""
    rng = random.Random(seed)
    base = [100_000 * (spike if i % 40 == 0 else 1) for i in range(ticks)]
    noise = lambda: 1 + 0.01 * rng.random() + (2 * rng.random() if rng.random() < 0.03 else 0)  # noqa: E731
    return [[int(v * scale * noise()) for v in base] for _ in range(count)]


def series(samples, digest="a", allocs=10.0, n=1):
    out = bench_exec.Series()
    out.meta = {"name": "x", "unit": "u"}
    out.tiers[n] = {"rounds": samples, "setups": [1], "digest": digest, "warmup": 1, "ticks": len(samples[0]),
                    "allocs_per_step": allocs}
    return out


class StatsTests(unittest.TestCase):
    def test_nearest_rank_percentile(self):
        values = list(range(1, 101))
        self.assertEqual([stats.percentile(values, q) for q in (500, 990, 999)], [50, 99, 100])
        self.assertEqual(stats.percentile([7], 990), 7)

    def test_denoise_drops_interference_but_keeps_own_spikes(self):
        clean = stats.denoise([[10, 90, 11], [10, 91, 500], [300, 90, 10]])
        self.assertEqual(clean, [10, 90, 10])

    def test_rounds_of_different_length_are_rejected(self):
        with self.assertRaises(ValueError):
            stats.denoise([[1, 2], [1]])

    def test_p999_needs_a_thousand_samples(self):
        self.assertIsNone(stats.summarize(rounds(4))["raw_p999_ns"])
        self.assertIsNotNone(stats.summarize(rounds(5))["raw_p999_ns"])


class JudgeTests(unittest.TestCase):
    def verdicts(self, base, head):
        return {m: r["verdict"] for m, r in stats.judge_time(base, head).items()}

    def test_same_code_is_same(self):
        self.assertEqual(set(self.verdicts(rounds(5), rounds(5, seed=2)).values()), {"same"})

    def test_uniform_slowdown_and_speedup(self):
        slow = self.verdicts(rounds(5), rounds(5, 1.3, seed=2))
        self.assertEqual(set(slow.values()), {"slower"})
        self.assertEqual(set(self.verdicts(rounds(5, 1.3), rounds(5, seed=2)).values()), {"faster"})

    def test_tail_only_regression_shows_in_p99(self):
        found = self.verdicts(rounds(5), rounds(5, seed=2, spike=8.0))
        self.assertEqual((found["p50"], found["p99"]), ("same", "slower"))

    def test_lucky_fast_rounds_are_not_a_regression(self):
        # 同一版本有快慢两种状态，基线碰巧抽中两次快的。
        base = rounds(2, 0.7) + rounds(3, seed=3)
        self.assertEqual(self.verdicts(base, rounds(5, seed=4))["mean"], "unsure")

    def test_tiny_absolute_change_is_ignored(self):
        self.assertEqual(self.verdicts([[100] * 50] * 5, [[900] * 50] * 5)["p99"], "same")

    def test_allocs_are_judged_without_statistics(self):
        self.assertEqual(stats.judge_allocs(1000, 1005)["verdict"], "same")
        self.assertEqual(stats.judge_allocs(1000, 1020)["verdict"], "slower")
        self.assertEqual(stats.judge_allocs(0, 1)["verdict"], "slower")
        self.assertEqual(stats.judge_allocs(1000, 10)["verdict"], "faster")


class CompareTests(unittest.TestCase):
    def test_regression_must_repeat(self):
        first = bench_judge.compare_case(series(rounds(5)), series(rounds(5, 1.3, seed=2)))
        self.assertTrue(bench_judge.needs_confirm(first))
        self.assertEqual(len(bench_judge.regressions(first)), 3)
        bench_judge.confirm(first, bench_judge.compare_case(series(rounds(5)), series(rounds(5, seed=2))))
        self.assertEqual(bench_judge.regressions(first), [])

    def test_alloc_regression_needs_no_repeat(self):
        rows = bench_judge.compare_case(series(rounds(5)), series(rounds(5, seed=2), allocs=20.0))
        self.assertFalse(bench_judge.needs_confirm(rows))
        self.assertEqual(bench_judge.regressions(rows), ["x n=1 分配次数 ×2.00"])

    def test_missing_tier_and_changed_state_are_noted(self):
        rows = bench_judge.compare_case(series(rounds(5)), series(rounds(5), digest="b"))
        self.assertIn("摘要不同", rows[0]["note"])
        rows = bench_judge.compare_case(series(rounds(5)), series(rounds(5), n=2))
        self.assertEqual([r["note"] for r in rows], ["只有一侧有此档"] * 2)
        self.assertIn("只有一侧", bench_judge.render_compare(rows))

    def test_nondeterministic_scene_is_rejected(self):
        doc = {"seed": 1, "tick_ms": 50, "cases": [{"name": "x", "unit": "u", "cap_note": "", "tiers": [
            {"n": 1, "digest": "a", "warmup": 0, "ticks": 1, "setup_ns": 1, "samples_ns": [1]}]}]}
        out = bench_exec.Series()
        out.add(doc)
        doc["cases"][0]["tiers"][0]["digest"] = "b"
        with self.assertRaises(RuntimeError):
            out.add(doc)

    def test_curve_report_renders(self):
        case = bench_judge.curve_case(series(rounds(5)))
        self.assertIn("| x | 1 |", bench_judge.render_curve([case]))


class RepoTests(unittest.TestCase):
    def test_tick_copies_are_identical(self):
        texts = {(ROOT / s / "scale_curve" / "tick.rs").read_text(encoding="utf-8") for *_, s in bench_exec.SUITES}
        self.assertEqual(len(texts), 1)

    def test_baseline_names_a_full_commit(self):
        doc = json.loads((ROOT / "tools/perf-baseline.json").read_text(encoding="utf-8"))
        self.assertEqual(doc["format"], "mw-game/perf-baseline/v1")
        self.assertTrue(re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", doc["commit"]))


if __name__ == "__main__":
    unittest.main()
