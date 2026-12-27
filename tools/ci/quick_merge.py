"""合并的默认走法：PR 检查全绿、PR 页面没有冲突、合到最新主干后未超行数/字节上限就合，不在本机编译。

合入重试时主干若前进，会重新核对行数/字节上限；合起来编不过的情况改由主干合入后的编译发现（main-check.yml）。
"""

import subprocess
import time
from pathlib import Path

from check_structure import MAX_BYTES, MAX_LINES, SOURCE


# 并发名额紧，每推一次重跑一整套（约十几个任务分钟）。
PUSH_HINT = "提示：等这次检查跑完；没有冲突不要合主干，改动攒齐一次推。"

CONFLICT = ("和最新主干有冲突，先同步主干。names-zh.json 冲突：git merge origin/main 后运行 "
            "python3 -B tools/merge_names.py。blocks.json、icons.json、walk_links.txt 冲突："
            "解完其他文件后运行 python3 -B tools/merge_generated.py")


class MergeTreeError(RuntimeError):
    """试合到最新主干时发生冲突、提交漂移或 git 失败，不能放行合并。"""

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


def merge(run, command, tries=4, wait=5, recheck=None):
    """别的 PR 恰好在同一刻合入时会被拒一次，重试前按最新主干重新核对。"""
    for attempt in range(tries):
        done = run(*command, check=False)
        output = done.stdout + done.stderr
        if done.returncode == 0 or "Base branch was modified" not in output or attempt == tries - 1:
            return done
        time.sleep(wait)
        if recheck is not None:
            reason = recheck()
            if reason:
                return subprocess.CompletedProcess(command, 2, "", reason)


def too_long(run, number, files, head=None):
    """合到最新主干后超过行数或字节上限的文件。几个 PR 各加几行时，单看各自的检查发现不了。"""
    files = [f for f in files if Path(f).suffix.lower() in SOURCE]
    if not files:
        return []
    main_ref = f"refs/premerge/main-{number}"
    pr_ref = f"refs/premerge/{number}"
    run("git", "fetch", "-q", "--force", "origin", f"refs/heads/main:{main_ref}", f"pull/{number}/head:{pr_ref}")
    if head:
        fetched = run("git", "rev-parse", pr_ref, check=False)
        actual = fetched.stdout.strip()
        if fetched.returncode == 0 and actual and actual != head:
            raise MergeTreeError("PR 在检查期间有新提交，请重新运行预检")
    merged = run("git", "merge-tree", "--write-tree", main_ref, pr_ref, check=False)
    if merged.returncode:
        if "CONFLICT" in merged.stdout:
            raise MergeTreeError(CONFLICT)
        detail = (merged.stderr or merged.stdout).strip()
        raise MergeTreeError(f"预检试合失败，无法核对行数上限：{detail}")
    parts = merged.stdout.split()
    if not parts:
        raise MergeTreeError("预检试合未返回树对象，无法核对行数上限")
    tree = parts[0]
    over = []
    for name in files:
        shown = run("git", "show", f"{tree}:{name}", check=False)
        if shown.returncode:
            continue  # 这个文件在合并结果里已删掉或改名。
        data = shown.stdout.replace("\r\n", "\n").encode()
        lines = len(data.splitlines())
        if lines > MAX_LINES or len(data) > MAX_BYTES:
            over.append(f"{name}（{lines} 行、{len(data)} 字节）")
    return over


def check_limits(run, number, files, head=None):
    try:
        over = too_long(run, number, files, head=head)
    except MergeTreeError as err:
        return str(err)
    if over:
        return f"合上主干后超过 {MAX_LINES} 行或 {MAX_BYTES} 字节：" + "、".join(over) + "。同步主干、拆开再合"
    return None


def finish(run, repo, number, head, merging, recheck=None):
    """按查过的提交合入；没给 --merge 时只打印命令。"""
    command = ["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{number}/merge", "-f", "merge_method=squash", "-f", f"sha={head}"]
    if not merging:
        print("可以合：" + " ".join(command))
        return 0
    done = merge(run, command, recheck=recheck)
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
        print(PUSH_HINT)
        return 2
    files = pr_files(api, repo, number)
    if unchecked(runs) and needs_basic(files):
        print("改到了代码但没有基本检查记录：先把主干同步进分支（PR 页的 update-branch），等检查跑完")
        return 2
    if mergeable(api, repo, number, pull) is False:
        print(CONFLICT)
        return 2
    recheck = lambda: check_limits(run, number, files, head=head)
    reason = recheck()
    if reason:
        print(reason)
        return 2
    return finish(run, repo, number, head, merging, recheck=recheck)
