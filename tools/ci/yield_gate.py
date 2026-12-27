"""让路：一个被反复撞的 PR 挂上 ci:next，改到同一批文件的内容 PR 先等它合入。

只有让路对象自己检查全绿、没有冲突时才挡别人，最多挡 10 分钟，从挂标签和检查全过两者里较晚的时刻起算；
没绿、有冲突或超时的谁也不挡。挂了多个就按挂的先后取第一个够格的。已经进了合并队列的不再挡别人
（排在后面的撞不到它）。急修、提速、修复类不拦，让路对象标题里写着“等 #N”的那个 N 也不拦（不然两边互相等）。
由 tools/premerge.py 调用。
"""

import re
from datetime import datetime, timedelta, timezone

from ci_front import CONTENT, tier
from quick_merge import not_green

LABEL = "ci:next"
LASTS = timedelta(minutes=10)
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


def green_at(api, repo, number):
    """让路对象没有冲突且检查全过时，返回最后一项检查跑完的时间；否则 None。"""
    pull = api(repo, f"pulls/{number}")
    if pull.get("mergeable") is not True:
        return None
    runs = api(repo, f"commits/{pull['head']['sha']}/check-runs?per_page=100")["check_runs"]
    if not runs or not_green(runs):
        return None
    done = [run["completed_at"] for run in runs if run.get("completed_at")]
    return moment(max(done)) if done else None


def queued(api, repo, number):
    """还在合并队列里。"""
    moves = [e for e in pages(api, repo, f"issues/{number}/timeline")
             if e.get("event") in ("added_to_merge_queue", "removed_from_merge_queue")]
    return bool(moves) and moves[-1]["event"] == "added_to_merge_queue"


def holder(api, repo, now):
    """现在该让谁：(PR 号, 标题, 失效时间)；没有则 None。"""
    found = api(repo, f"issues?labels={LABEL.replace(':', '%3A')}&state=open&sort=updated&per_page=30")
    labelled = [item for item in found if "pull_request" in item]
    waiting = [(labeled_at(api, repo, item["number"]), item["number"], item) for item in labelled]
    for since, number, item in sorted(entry for entry in waiting if entry[0]):
        green = green_at(api, repo, number)
        if green is None or queued(api, repo, number):
            continue
        end = max(since, green) + LASTS
        if now < end:
            return number, item["title"], end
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
