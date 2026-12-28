"""超大工厂基准汇总的单测。"""

import unittest

import factory_report as report


def row(commit, value, host="甲"):
    return {"date": "2026-01-01", "commit": commit, "host": host, "runs": 3,
            "sizes": {"1000": {"sim_ms.p50": value}}}


class FactoryReportTest(unittest.TestCase):
    def test_range_spans_all_runs(self):
        runs = [{"sim_ms": {"p50": v}} for v in (3.0, 1.0, 2.0)]
        self.assertEqual(report.ranges(runs), {"sim_ms.p50": [1.0, 3.0]})

    def test_slower_only_when_whole_range_passes_the_old_worst(self):
        old = row("a" * 40, [1.0, 1.2])
        self.assertEqual(report.regressions(old, row("b" * 40, [1.3, 2.0])), [])
        found = report.regressions(old, row("b" * 40, [1.5, 1.6]))
        self.assertEqual([f["key"] for f in found], ["sim_ms.p50"])

    def test_compares_only_with_the_same_machine(self):
        history = [row("a" * 40, [1, 1]), row("b" * 40, [9, 9], host="乙")]
        self.assertEqual(report.previous(history, row("c" * 40, [1, 1]))["commit"], "a" * 40)
        self.assertIn("变慢", report.document(history + [row("c" * 40, [5, 5])]))

    def test_software_rendering_drops_the_whole_frame_time(self):
        text = "- 显卡：llvmpipe\n## walk-moving\n| 全部 | 500.0 | 0 |\n| 整帧含显卡 | 9000.0 | 0 |\n"
        self.assertEqual(report.parse_frames(text), {"frame_cpu_ms": 0.5})
        self.assertEqual(report.parse_frames(text.replace("llvmpipe", "独显"))["frame_total_ms"], 9.0)


if __name__ == "__main__":
    unittest.main()
