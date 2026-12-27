"""让路：一个被反复撞的 PR 挂上 ci:next，改到同一批文件的内容 PR 先等它合入。

让路对象要没有冲突且检查全绿才挡别人；挂 ci:urgent 的（修主干红）不看这两条。
挂标签起 30 分钟自动失效。同时挂了几个时只认最早挂的、够条件的那个。急修、提速、修复类不拦，
让路对象标题里写着“等 #N”的那个 N 也不拦（不然两边互相等）。由 tools/premerge.py 调用。
"""

import re
from datetime import datetime, timedelta, timezone

from ci_front import CONTENT, URGENT, tier
from quick_merge import not_green

LABEL = "ci:next"
LASTS = timedelta(minutes=30)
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
    return datetime.fromisoformat(max(times).replace("Z", "+00:00")) if times else None


def ready(api, repo, item):
    """现在就能合，或者是修主干红的。"""
    if tier(item["title"], [label["name"] for label in item.get("labels", [])]) == URGENT:
        return True
    pull = api(repo, f"pulls/{item['number']}")
    if pull.get("mergeable") is False:
        return False
    runs = api(repo, f"commits/{pull['head']['sha']}/check-runs?per_page=100")["check_runs"]
    return not not_green(runs)


def holder(api, repo, now):
    """现在该让谁：(挂上时间, PR 号, 标题)；没有则 None。"""
    live = []
    for item in pages(api, repo, f"issues?labels={LABEL.replace(':', '%3A')}&state=open"):
        if "pull_request" not in item:
            continue
        since = labeled_at(api, repo, item["number"])
        if since and now - since < LASTS and ready(api, repo, item):
            live.append((since, item["number"], item["title"]))
    return min(live, default=None)


def blocked(api, repo, number, pull, now=None):
    """这个 PR 现在要让路时返回给人看的说明，否则 None。"""
    found = holder(api, repo, now or datetime.now(timezone.utc))
    if not found:
        return None
    since, first, title = found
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
            f"等它合入再合；最迟 {since + LASTS:%H:%M} UTC 自动失效。")
