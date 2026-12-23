"""合并的默认走法：PR 检查全绿、PR 页面没有冲突就合，不在本机编译。

合起来编不过的情况改由主干合入后的检查发现（main-check.yml）。
"""

import time

# 改到这些文件的 PR 应该带着基本检查记录，和 基本检查工作流 basic.yml 的触发路径一致。
NEEDS_BASIC = (".rs", ".wgsl", "Cargo.toml", "Cargo.lock")


# 这些任务改到只在版本标签上跑（#2554、#2557）。旧 PR 上被取消或失败的记录不再拦合并。
RETIRED = {"clippy", "play-tests", "格式与静态检查", "测试与回放", "network", "check", "生成并验证展示世界",
           "windows-x64", "arm64-v8a", "x86_64", "从空手到铁器"}


def not_green(runs):
    """返回没有通过的检查。一个检查都没有也算没过。"""
    if not runs:
        return ["还没有检查"]
    latest = {}
    for item in sorted(runs, key=lambda r: r["started_at"] or ""):
        latest[item["name"]] = item  # 重跑过的只看最后一次。
    good = {"success", "neutral", "skipped"}
    return [f"{n}（{r['conclusion'] or r['status']}）" for n, r in latest.items() if r["conclusion"] not in good and n.split(" (")[0] not in RETIRED]


def unchecked(runs):
    """PR 提交上没有任何基本检查记录：开得早、之后没再推送的 PR。"""
    return not any(r["name"].startswith("基本检查") for r in runs)


def split_red(waiting, known):
    """分出按别处已知的红放行的检查。只放行跑完且失败的，没跑完和取消的照样拦。"""
    red = [w for w in waiting if w.endswith("（failure）") and w[:-len("（failure）")] in known]
    return red, [w for w in waiting if w not in red]


def needs_basic(files):
    return any(f.endswith(NEEDS_BASIC) or f.startswith("tools/ci/") or "rust-toolchain" in f for f in files)


def mergeable(api, repo, number, pull, wait=3):
    """托管端异步算冲突，刚推送或主干刚动时先是空值。"""
    for _ in range(10):
        if pull.get("mergeable") is not None:
            break
        time.sleep(wait)
        pull = api(repo, f"pulls/{number}")
    return pull.get("mergeable")


def pr_files(api, repo, number):
    files = []
    for page in range(1, 31):
        batch = api(repo, f"pulls/{number}/files?per_page=100&page={page}")
        files += [item["filename"] for item in batch]
        if len(batch) < 100:
            break
    return files


def merge(run, command, tries=4, wait=5):
    """别的 PR 恰好在同一刻合入时 会被拒一次，重试即可。"""
    for attempt in range(tries):
        done = run(*command, check=False)
        output = done.stdout + done.stderr
        if done.returncode == 0 or "Base branch was modified" not in output or attempt == tries - 1:
            return done
        time.sleep(wait)


def finish(run, repo, number, head, merging):
    """按查过的提交合入；没给 --merge 时只打印命令。"""
    command = ["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{number}/merge", "-f", "merge_method=squash", "-f", f"sha={head}"]
    if not merging:
        print("可以合：" + " ".join(command))
        return 0
    done = merge(run, command)
    print("已合入" if done.returncode == 0 else f"合入失败：{(done.stdout + done.stderr).strip()}")
    return 0 if done.returncode == 0 else 2


def quick(api, run, repo, number, pull, merging, known_red):
    head = pull["head"]["sha"]
    runs = api(repo, f"commits/{head}/check-runs?per_page=100")["check_runs"]
    red, waiting = split_red(not_green(runs), known_red)
    if red:
        print("按别处已知的红放行：" + "、".join(red))
    if waiting:
        print("检查没有全部通过：" + "、".join(waiting))
        return 2
    if unchecked(runs) and needs_basic(pr_files(api, repo, number)):
        print("改到了代码但没有基本检查记录：先把主干同步进分支（PR 页的 update-branch），等检查跑完")
        return 2
    if mergeable(api, repo, number, pull) is False:
        print("和最新主干有冲突，先同步主干")
        return 2
    return finish(run, repo, number, head, merging)
