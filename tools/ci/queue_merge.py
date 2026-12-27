"""主干开了合并队列时的走法：PR 检查全绿、没有冲突就送进队列，等它合入。

队列在最新主干（含排在前面的 PR）上重跑必过检查，所以这里不编译、不查行数上限。
"""

import time

from quick_merge import CONFLICT, PUSH_HINT, mergeable, not_green, split_red

# 进队列后最多等这么久；超时不会撤出队列。
WAIT_SECONDS = 20 * 60
POLL_SECONDS = 20
EVICTED = "removed_from_merge_queue"


def enabled(api, repo):
    """main 上生效的分支规则里有没有合并队列。开关在仓库设置里，随时可能变，每次现查。"""
    return any(rule["type"] == "merge_queue" for rule in api(repo, "rules/branches/main"))


def enqueue_commands(repo, number):
    """通用命令行走图接口；云端会话不放行图接口，改走它自己的自动合并端点。"""
    return [["gh", "pr", "merge", str(number), "--repo", repo, "--auto", "--squash"],
            ["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{number}/ccr/auto_merge", "-f", "merge_method=squash"]]


def evictions(api, repo, number):
    events = api(repo, f"issues/{number}/timeline?per_page=100")
    return sum(event.get("event") == EVICTED for event in events)


def wait(api, repo, number, before, sleep):
    for _ in range(WAIT_SECONDS // POLL_SECONDS):
        pull = api(repo, f"pulls/{number}")
        if pull.get("merged"):
            print("已合入")
            return 0
        if pull["state"] != "open":
            print("PR 被关掉了，没有合入")
            return 2
        if evictions(api, repo, number) > before:
            print("被合并队列踢出：看 PR 页哪项检查失败，修好再合")
            return 2
        sleep(POLL_SECONDS)
    print("还在合并队列里，没有合入。看 PR 页；不用重复提交")
    return 2


def queue(api, run, repo, number, pull, merging, known_red, sleep=time.sleep):
    runs = api(repo, f"commits/{pull['head']['sha']}/check-runs?per_page=100")["check_runs"]
    red, waiting = split_red(not_green(runs), known_red)
    if red:
        print("按别处已知的红放行（必过检查红了队列照样不收）：" + "、".join(red))
    if waiting:
        print("检查没有全部通过：" + "、".join(waiting))
        print(PUSH_HINT)
        return 2
    if mergeable(api, repo, number, pull) is False:
        print(CONFLICT)
        return 2
    commands = enqueue_commands(repo, number)
    if not merging:
        print("可以进合并队列：加 --merge，或在 PR 页点 Merge when ready")
        return 0
    before = evictions(api, repo, number)
    errors = []
    for command in commands:
        done = run(*command, check=False)
        if done.returncode == 0:
            print("已提交给合并队列，等它合入", flush=True)
            return wait(api, repo, number, before, sleep)
        errors.append((done.stdout + done.stderr).strip())
    print("进队列失败，到 PR 页点 Merge when ready：\n" + "\n".join(errors))
    return 2
