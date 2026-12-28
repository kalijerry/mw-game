"""混合工厂按规模和储能配置分别核对，失败不能复用旧报告。"""

import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import mixed_report
import run_scale_bench


def sample(flags):
    storage = "--no-storage" not in flags
    tiers = []
    for n in map(int, flags[flags.index("--sizes") + 1].split(",")):
        runs = []
        for threads in (4, 1, 8, 2):
            total = {"median_ns": 8_000_000 // threads, "p99_ns": 20_000_000}
            runs.append({"threads": threads, "digest": f"{n + int(storage):016x}", "worked": n,
                         "in_transit": 5, "delivered": n + int(storage), "live_bytes": -80,
                         "phases": {"total": total}})
        tiers.append({"n": n, "runs": runs})
    return {"format": "mw-game/mixed-factory/v1", "storage": storage, "steps": 100, "tiers": tiers}


def output(flags, doc):
    Path(flags[flags.index("--out") + 1]).write_text(json.dumps(doc), encoding="utf-8")
    return 0


class MixedReportTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.out = Path(tmp.name)
        self.report = self.out / "mixed-factory.md"

    def test_nightly_uses_two_launches_and_preserves_comparison(self):
        comparison = self.out / "report.md"
        comparison.write_text("对照", encoding="utf-8")
        with patch.object(run_scale_bench, "cargo", side_effect=lambda _, f: output(f, sample(f))) as cargo:
            code = run_scale_bench.main(["--skip-curve", "--skip-mem", "--full", "--out-dir", str(self.out)])
        self.assertEqual(code, 0)
        self.assertEqual(cargo.call_count, 2)
        self.assertEqual(comparison.read_text(encoding="utf-8"), "对照")
        text = self.report.read_text(encoding="utf-8")
        self.assertEqual(text.count("### 规模 100000"), 2)
        self.assertEqual(text.count("| 4 | 2.000 | 20.000 | 4.00× | -80 |"), 6)

    def test_mismatched_counts_are_detected_even_when_digest_agrees(self):
        for key in ("worked", "delivered", "in_transit", "digest"):
            def drift(flags):
                doc = sample(flags)
                if not doc["storage"]:
                    run = doc["tiers"][0]["runs"][0]
                    run[key] = "f" * 16 if key == "digest" else 42
                return output(flags, doc)
            with self.subTest(field=key):
                self.assertFalse(mixed_report.measure(self.out, (1000,), drift))
                text = self.report.read_text(encoding="utf-8")
                self.assertIn(key, text)
                self.assertNotIn("加速比", text)

    def test_missing_duplicate_and_wrong_group(self):
        for change in ("missing", "duplicate", "wrong_group", "wrong_size"):
            doc = sample(["--sizes", "1000"])
            runs = doc["tiers"][0]["runs"]
            if change == "missing":
                runs.pop()
            elif change == "duplicate":
                runs.append(runs[0])
            elif change == "wrong_group":
                doc["storage"] = False
            else:
                doc["tiers"][0]["n"] = 10000
            with self.subTest(change=change), self.assertRaises(ValueError):
                mixed_report.section(doc, True, (1000,))

    def test_failed_or_empty_run_cannot_reuse_old_results(self):
        self.assertTrue(mixed_report.measure(self.out, (1000,), lambda f: output(f, sample(f))))
        self.assertFalse(mixed_report.measure(self.out, (1000,), lambda f: 1 if "--no-storage" in f else 0))
        text = self.report.read_text(encoding="utf-8")
        for name in mixed_report.FILES.values():
            self.assertIn(name, text)
            self.assertFalse((self.out / name).exists())
        self.assertNotIn("加速比", text)
