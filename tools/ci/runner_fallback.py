#!/usr/bin/env python3
"""自建机器掉线或排满时，让等了太久的任务改在托管机器上跑。

同一标签只要有任务正在跑，就说明机器在线、只是在排队：托管机器的并发同样排满，挪过去多半更慢，
所以要等到 30 分钟才挪；没有任务在跑的标签按掉线算，10 分钟就挪。

用法：python3 -B tools/ci/runner_fallback.py 所有者/仓库 [--minutes 10] [--dry-run]
做法是取消那次运行、只重跑没成功的任务；basic.yml 见到第二次尝试就用 托管机器。
"""

import argparse
import json
import os
import subprocess
import sys
import time
from datetime import datetime, timezone

# 常驻自建机器的标签；临时机器的标签从仓库变量 CI_TEMP_RUNNER 传进来。
LABEL = "mw-game"
WORKFLOW = "basic.yml"
MINUTES = 10
# 机器在线时最多等这么久。
LONGEST = 30


def offline(jobs, labels):
    """这些标签里没有任何任务正在跑的那几个。"""
    return set(labels) - {label for job in jobs if job["status"] == "in_progress" for label in job.get("labels", [])}


def stuck(jobs, now, minutes=MINUTES, labels=(LABEL,)):
    """有没有等自建机器超过时限、还没开始的任务。"""
    return any(
        job["status"] == "queued" and set(labels) & set(job.get("labels", []))
        and (now - datetime.fromisoformat(job["created_at"].replace("Z", "+00:00"))).total_seconds() > minutes * 60
        for job in jobs
    )


def gh(*args, check=True):
    done = subprocess.run(["gh", "api", *args], capture_output=True, encoding="utf-8")
    if done.returncode:
        if check:
            sys.exit(f"接口调用失败：{' '.join(args)}\n{done.stderr.strip()}")
        return None
    return json.loads(done.stdout) if done.stdout.strip() else {}


def overdue(jobs, now, minutes, down, labels):
    """该挪了没有：掉线的标签等过 minutes 分钟，在线的等过 LONGEST 分钟。"""
    return stuck(jobs, now, minutes, down) or stuck(jobs, now, LONGEST, labels)


def move(base):
    """取消后重跑没成功的任务。返回是否排回去了。"""
    if gh("-X", "POST", f"{base}/cancel", check=False) is None:
        return False
    for _ in range(30):
        time.sleep(2)
        run = gh(base, check=False)
        if run and run["status"] == "completed":
            break
    return gh("-X", "POST", f"{base}/rerun-failed-jobs", check=False) is not None


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("repo")
    parser.add_argument("--minutes", type=int, default=MINUTES)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    now = datetime.now(timezone.utc)
    failed = 0
    labels = tuple(filter(None, (LABEL, os.environ.get("CI_TEMP_RUNNER"))))
    runs = []
    for status in ("queued", "in_progress"):
        path = f"repos/{args.repo}/actions/workflows/{WORKFLOW}/runs?status={status}&per_page=100"
        for run in gh(path)["workflow_runs"]:
            base = f"repos/{args.repo}/actions/runs/{run['id']}"
            runs.append((run, base, gh(f"{base}/jobs?per_page=100")["jobs"]))
    known, down = labels, offline([job for _, _, jobs in runs for job in jobs], labels)
    for run, base, jobs in runs:
        # 第二次尝试起已经在托管机器上。
        if run["run_attempt"] != 1 or not overdue(jobs, now, args.minutes, down, known):
            continue
        print(f"改到托管机器：{run['head_branch']} · {run['id']}", flush=True)
        if not args.dry_run and not move(base):
            print(f"没能重跑：gh api -X POST {base}/rerun-failed-jobs", flush=True)
            failed += 1
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
