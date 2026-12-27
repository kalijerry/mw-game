#!/usr/bin/env python3
"""把自动代玩的单种子 JSON 汇成明细表写进仓库，并给出内容总表“实测”栏的一句话。

用法：
  python3 -B tools/playtest/autoplay_table.py JSON目录 --name 06-info --title 信息时代
同一种子的走法受真实时间影响，结果不固定：每个种子多跑几次，把各次的 JSON 放进同一目录，
“做成”就是按次数算的成功率。
加 --write-measured 时，把那句话写进 docs/design/content/volume/rows/<name>.json。
"""

import argparse
import datetime
import json
import pathlib
import statistics
import subprocess
from collections import Counter

ROOT = pathlib.Path(__file__).resolve().parents[2]
VOLUME = ROOT / "docs/design/content/volume"


def clock(secs):
    total = round(secs)
    return f"{total // 60}:{total % 60:02d}"


def load(directory):
    """一个 JSON 是一次跑，取它最后一次尝试（通过就停）；同一种子可以有多个 JSON。"""
    runs = []
    for path in sorted(pathlib.Path(directory).rglob("*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        if "attempts" in data and data["attempts"]:
            runs.append((data["seed"], data["attempts"][-1]))
    return sorted(runs, key=lambda run: run[0])


def milestones(runs):
    """按跑得最远的那个种子排里程碑顺序。"""
    order = []
    for _, attempt in sorted(runs, key=lambda run: -len(run[1]["stages"])):
        for stage in attempt["stages"]:
            key = (stage["era"], stage["name"])
            if key not in order:
                order.append(key)
    return order


def rows(runs):
    for era, name in milestones(runs):
        seen = [
            (seed, s)
            for seed, a in runs
            for s in a["stages"]
            if (s["era"], s["name"]) == (era, name)
        ]
        done = [s for _, s in seen if s["done"]]
        stuck = [(seed, s) for seed, s in seen if not s["done"]]
        why = "—"
        if stuck:
            reason, count = Counter(s["stuck"] for _, s in stuck).most_common(1)[0]
            seed, sample = next(x for x in stuck if x[1]["stuck"] == reason)
            where = sample.get("stuck_pos")
            at = f" @ {tuple(where)}" if where else ""
            why = f"{reason}（{count} 次，如种子 {seed}{at}）".replace("|", "／")
        yield {
            "era": era,
            "name": name,
            "tried": len(seen),
            "done": len(done),
            "median": statistics.median(s["game_secs"] for s in done) if done else None,
            "deaths": sum(s.get("deaths", 0) for _, s in seen),
            "pulled": sum(s.get("pulled", 0) for _, s in seen),
            "why": why,
        }


def measured(runs, table):
    """一句话：几次（或几个种子）里几个做到、做到哪一步、游戏内用时中位数合计、主要卡在哪。"""
    total = len(runs)
    reached = [r for r in table if r["done"] * 2 > total]
    worst = next((r for r in table if r["done"] * 2 <= total), None)
    finished = sum(all(s["done"] for s in a["stages"]) for _, a in runs)
    repeated = len({seed for seed, _ in runs}) < total
    text = f"{finished}/{total} {'次' if repeated else '个种子'}全部做完"
    if reached:
        secs = sum(r["median"] for r in reached)
        text += (
            f"，过半{'次数' if repeated else '种子'}做到{reached[-1]['name']}，"
            f"各里程碑中位用时合计约 {secs / 60:.0f} 分钟"
        )
    if worst:
        text += f"；卡在{worst['name']}"
    return text


def render(title, runs, table, sentence, version, day):
    counts = Counter(seed for seed, _ in runs)
    seeds = "、".join(
        f"{seed}（{n} 次）" if n > 1 else str(seed) for seed, n in counts.items()
    )
    out = [
        f"# 代玩明细：{title}",
        "",
        f"{day}，版本 {version}，种子 {seeds}。用时都是游戏内时间。",
        "",
        sentence + "。",
        "",
        "| 时代 | 里程碑 | 做成 | 用时中位数 | 死亡合计 | 被拉回 | 主要卡点 |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for r in table:
        median = clock(r["median"]) if r["median"] is not None else "—"
        out.append(
            f"| {r['era']} | {r['name']} | {r['done']}/{r['tried']} | {median} "
            f"| {r['deaths']} | {r['pulled']} | {r['why']} |"
        )
    return "\n".join(out) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory")
    parser.add_argument("--name", required=True, help="表的文件名，如 06-info")
    parser.add_argument("--title", required=True)
    parser.add_argument("--write-measured", action="store_true")
    args = parser.parse_args()
    runs = load(args.directory)
    if not runs:
        parser.error(f"{args.directory} 里没有单种子 JSON")
    table = list(rows(runs))
    sentence = measured(runs, table)
    version = subprocess.check_output(
        ["git", "-C", str(ROOT), "rev-parse", "--short=8", "HEAD"], text=True
    ).strip()
    day = datetime.datetime.now(datetime.timezone.utc).date().isoformat()
    target = VOLUME / "autoplay" / f"{args.name}.md"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(
        render(args.title, runs, table, sentence, version, day), encoding="utf-8"
    )
    print(f"写好 {target.relative_to(ROOT)}\n{sentence}")
    if args.write_measured:
        row = VOLUME / "rows" / f"{args.name}.json"
        text = row.read_text(encoding="utf-8")
        old = json.dumps(json.loads(text)["measured"], ensure_ascii=False)
        new = json.dumps(sentence, ensure_ascii=False)
        row.write_text(
            text.replace(f'"measured": {old}', f'"measured": {new}', 1),
            encoding="utf-8",
        )
        subprocess.check_call(["python3", "-B", str(ROOT / "tools/volume_table.py")])


if __name__ == "__main__":
    main()
