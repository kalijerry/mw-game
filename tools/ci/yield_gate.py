"""让路：一个被反复撞的 PR 挂上 ci:next，改到同一批文件的内容 PR 先等它合入。

同一时间只有一个让路对象，其余挂了标签的按挂的先后排队，轮到时起算 30 分钟，过时自动失效。
让路对象有冲突或检查失败就先失去让路（修好后按原来的先后回来），检查在跑时照样受保护；
挂 ci:urgent 的（修主干红）不看这两条。已经进了合并队列的不再挡别人（排在后面的撞不到它），下一个从它进队起算时间。急修、提速、修复类不拦，让路对象标题里写着“等 #N”的那个 N
也不拦（不然两边互相等）。由 tools/premerge.py 调用。
"""

import re
from datetime import datetime, timedelta, timezone

from ci_front import CONTENT, URGENT, tier
from quick_merge import not_green

LABEL = "ci:next"
LASTS = timedelta(minutes=30)
FAILED = ("（failure）", "（timed_out）")
WAITS_ON = re.compile(r"等\s*#(\d+)")
SHOWN = 3


def pages(api, repo, path):
    join, page = "&" if "?" in path else "?", 1
    while True:
        batch = api(repo, f"{path}{join}per_page=100&page={page}")
        yield from batch
        if len(batch) < 100:
            return
        page += 1


def changed(api, repo, number):
    """PR 改到的文件，改名的新旧路径都算。"""
    found = set()
    for item in pages(api, repo, f"pulls/{number}/files"):
        found.add(item["filename"])
        found.add(item.get("previous_filename", item["filename"]))
    return found


def labeled_at(api, repo, number):
    """最后一次挂上 ci:next 的时间。"""
    times = [e["created_at"] for e in pages(api, repo, f"issues/{number}/events")
             if e["event"] == "labeled" and e["label"]["name"] == LABEL]
    return moment(max(times)) if times else None


def moment(text):
    return datetime.fromisoformat(text.replace("Z", "+00:00"))


def lost(api, repo, item):
    """这个让路对象现在合不了：有冲突或有检查失败。检查没跑完不算。"""
    if tier(item["title"], [label["name"] for label in item.get("labels", [])]) == URGENT:
        return False
    pull = api(repo, f"pulls/{item['number']}")
    if pull.get("mergeable") is False:
        return True
    runs = api(repo, f"commits/{pull['head']['sha']}/check-runs?per_page=100")["check_runs"]
    return any(waiting.endswith(FAILED) for waiting in not_green(runs))


def queued_at(api, repo, number):
    """还在合并队列里时返回进队时间，否则 None。"""
    moves = [e for e in pages(api, repo, f"issues/{number}/timeline")
             if e.get("event") in ("added_to_merge_queue", "removed_from_merge_queue")]
    if moves and moves[-1]["event"] == "added_to_merge_queue":
        return moment(moves[-1]["created_at"])
    return None


def labelled(api, repo, state):
    found = api(repo, f"issues?labels={LABEL.replace(':', '%3A')}&state={state}&sort=updated&per_page=30")
    return [item for item in found if "pull_request" in item]


def holder(api, repo, now):
    """现在该让谁：(PR 号, 标题, 失效时间)；没有则 None。"""
    queue = [(labeled_at(api, repo, item["number"]), item["number"], item) for item in labelled(api, repo, "open")]
    queue = sorted(entry for entry in queue if entry[0])
    if not queue:
        return None
    # 前一个合掉或过期之后，下一个才开始计时。
    free = max((moment(item["closed_at"]) for item in labelled(api, repo, "closed")), default=None)
    for since, number, item in queue:
        entered = queued_at(api, repo, number)
        if entered:
            free = max(free or entered, entered)
            continue
        end = max(since, free or since) + LASTS
        if lost(api, repo, item):
            continue
        if now < end:
            return number, item["title"], end
        free = end
    return None


def blocked(api, repo, number, pull, now=None):
    """这个 PR 现在要让路时返回给人看的说明，否则 None。"""
    found = holder(api, repo, now or datetime.now(timezone.utc))
    if not found:
        return None
    first, title, end = found
    labels = [label["name"] for label in pull.get("labels", [])]
    if number == first or tier(pull.get("title", ""), labels) != CONTENT:
        return None
    if str(number) in WAITS_ON.findall(title):
        return None
    shared = sorted(changed(api, repo, number) & changed(api, repo, first))
    if not shared:
        return None
    names = "、".join(shared[:SHOWN]) + (f" 等 {len(shared)} 个文件" if len(shared) > SHOWN else "")
    return (f"让路：#{first} 挂了 {LABEL}，和本 PR 都改了 {names}。"
            f"等它合入再合；最迟 {end:%H:%M} UTC 自动失效。")
