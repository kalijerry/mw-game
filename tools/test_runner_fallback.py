"""自建机器退回的判断，以及它和基本检查工作流用的是同一个标签。"""

import importlib.util
import unittest
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("runner_fallback", ROOT / "tools/ci/runner_fallback.py")
runner_fallback = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner_fallback)

NOW = datetime(2026, 1, 1, 12, 0, tzinfo=timezone.utc)


def job(status="queued", label="mw-game", created="2026-01-01T11:45:00Z"):
    return {"status": status, "labels": [label], "created_at": created}


class RunnerFallbackTest(unittest.TestCase):
    def test_only_long_queued_self_hosted_jobs_count(self):
        self.assertTrue(runner_fallback.stuck([job()], NOW))
        self.assertFalse(runner_fallback.stuck([job(status="in_progress")], NOW))
        self.assertFalse(runner_fallback.stuck([job(label="ubuntu-24.04")], NOW))
        self.assertFalse(runner_fallback.stuck([job(created="2026-01-01T11:55:00Z")], NOW))
        self.assertTrue(runner_fallback.stuck([job(label="wsl-tmp")], NOW, labels=("mw-game", "wsl-tmp")))

    def test_a_label_with_a_running_job_is_not_offline(self):
        jobs = [job(status="in_progress"), job(label="wsl-tmp")]
        self.assertEqual(runner_fallback.offline(jobs, ("mw-game", "wsl-tmp")), {"wsl-tmp"})

    def test_workflow_uses_the_same_label(self):
        workflow = next(ROOT.glob(f".*/workflows/{runner_fallback.WORKFLOW}")).read_text(encoding="utf-8")
        self.assertIn(f"'{runner_fallback.LABEL}')) || 'ubuntu-24.04'", workflow)


if __name__ == "__main__":
    unittest.main()
