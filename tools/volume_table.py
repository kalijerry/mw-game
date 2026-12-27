"""把完整版内容体量的分行数据汇成总表。

每个时代和支线一个文件：docs/design/content/volume/rows/*.json。各线只改自己那一行。
总表由统筹的人定期统一重写，普通提交不用带上，免得各线互相冲突：
    python3 -B tools/volume_table.py --check  # 核对各行写法，且总量达标
    python3 -B tools/volume_table.py          # 重写总表
"""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
HOME = ROOT / "docs/design/content/volume"
TABLE = HOME / "table.md"
# 每块现有玩法最多能撑多少任务，还缺哪些工序；由统筹维护，各线不用改。
FITS = HOME / "fits.json"
BASES = ("写尽", "折算", "在途")
QUESTS = ROOT / "crates/mw-packs/data/quests"
# 已合入但不合质量标准的章节和任务，不计入合格任务。
DEBT = ROOT / "docs/design/quests/debt.txt"
# 四类任务各估多少分钟：见识一步、接一道工序、搭一条产线、建一座工厂。等实测后校准。
MINUTES = {"step": 20, "process": 75, "line": 240, "plant": 600}
STATES = ("没有", "部分", "能做出", "补齐")
KINDS = ("时代", "支线")
MIN_QUESTS = 3000
MIN_HOURS = 6500


def quests(block):
    return sum(block["quests"].values())


def hours(block):
    return sum(MINUTES[kind] * n for kind, n in block["quests"].items()) / 60


def load(folder=HOME / "rows", fits=FITS):
    rows = []
    room = json.loads(fits.read_text(encoding="utf-8"))
    for path in sorted(folder.glob("*.json")):
        row = json.loads(path.read_text(encoding="utf-8"))
        problems = inspect(row)
        if problems:
            raise ValueError(f"{path.name}：" + "；".join(problems))
        row["written"], row["sound"] = written(path.stem)
        for block in row["blocks"]:
            block["room"] = room.get(block["name"])
        rows.append(row)
    return rows


def written(name, folder=QUESTS, debt=DEBT):
    """文件名以这一行的文件名开头的章节里（写了多少个任务，其中多少个合格）。"""
    lines = debt.read_text(encoding="utf-8").splitlines() if debt.is_file() else []
    owed = {line.strip() for line in lines}
    files = folder.glob(f"*/{name}*.json")
    found = [q for f in files for q in json.loads(f.read_text(encoding="utf-8")).get("quests", [])]
    return len(found), sum(q["id"] not in owed and q["chapter"] not in owed for q in found)


def fits(blocks):
    """现有玩法能撑的任务数，没核过的块不计。"""
    return sum(b["room"]["fits"] for b in blocks if b["room"])


def room(row):
    """这一行现有能撑的任务数。已经写出来的合格任务自然撑得起，估数偏低时以它为准。"""
    return max(fits(row["blocks"]), row["sound"])


def inspect(row):
    """返回这一行写错的地方。"""
    bad = []
    if row.get("kind") not in KINDS:
        bad.append("kind 只能是时代或支线")
    if not row.get("measured"):
        bad.append("measured 要写实测结果，没测就写未测")
    for block in row.get("blocks", []):
        name = block.get("name", "未命名")
        if set(block.get("quests", {})) != set(MINUTES):
            bad.append(f"{name} 的 quests 要写全四类")
        elif any(not isinstance(n, int) or n < 0 for n in block["quests"].values()):
            bad.append(f"{name} 的任务数要是非负整数")
        if block.get("state") not in STATES:
            bad.append(f"{name} 的 state 只能是{'、'.join(STATES)}")
        if not block.get("chain"):
            bad.append(f"{name} 没写工序链")
        if not isinstance(block.get("issue"), int):
            bad.append(f"{name} 没有对应单子")
    if not row.get("blocks"):
        bad.append("没有内容块")
    return bad


def totals(rows):
    blocks = [b for row in rows for b in row["blocks"]]
    return sum(map(quests, blocks)), sum(map(hours, blocks))


def render(rows):
    out = [
        "# 完整版内容总表",
        "",
        "本页由 `python3 -B tools/volume_table.py` 从 `rows/` 生成，不要直接改。写法和标准见[说明](README.md)。",
        "",
        "## 总览",
        "",
        "| 类别 | 名称 | 目标任务 | 现有能撑 | 已写任务 | 合格任务 | 预计小时 | 补齐的块 | 代玩实测 | 主要缺口 |",
        "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |",
    ]
    for row in rows:
        done = sum(b["state"] == "补齐" for b in row["blocks"])
        out.append(
            f"| {row['kind']} | {row['name']} | {sum(map(quests, row['blocks']))} | {room(row)} "
            f"| {row['written']} | {row['sound']} "
            f"| {sum(map(hours, row['blocks'])):.0f} | {done}/{len(row['blocks'])} "
            f"| {row['measured']} | {'；'.join(row['gaps'])} |"
        )
    count, time = totals(rows)
    done = sum(b["state"] == "补齐" for row in rows for b in row["blocks"])
    size = sum(len(row["blocks"]) for row in rows)
    ready = sum(row["written"] for row in rows)
    sound = sum(row["sound"] for row in rows)
    able = sum(room(row) for row in rows)
    out += [f"| 合计 | | {count} | {able} | {ready} | {sound} | {time:.0f} | {done}/{size} | | |", ""]
    for row in rows:
        out += [
            f"## {row['name']}",
            "",
            "| 内容块 | 工序链 | 见识 | 工序 | 产线 | 工厂 | 预计小时 | 现状 | 单子 |",
            "| --- | --- | ---: | ---: | ---: | ---: | ---: | --- | --- |",
        ]
        for b in row["blocks"]:
            numbers = " | ".join(str(b["quests"][kind]) for kind in MINUTES)
            out.append(
                f"| {b['name']} | {b['chain']} | {numbers} | {hours(b):.0f} | {b['state']} | #{b['issue']} |"
            )
        out += ["", "| 内容块 | 目标 | 现有能撑 | 依据 | 要补的玩法 |", "| --- | ---: | ---: | --- | --- |"]
        for b in row["blocks"]:
            cell = b["room"] or {"fits": "—", "basis": "未核", "need": ""}
            need = cell["need"] or "—"
            out.append(f"| {b['name']} | {quests(b)} | {cell['fits']} | {cell['basis']} | {need} |")
        out.append("")
    return "\n".join(out)


def main(argv):
    rows = load()
    count, time = totals(rows)
    if "--check" not in argv:
        TABLE.write_text(render(rows), encoding="utf-8")
        print(f"{count} 个任务，约 {time:.0f} 小时。")
        return 0
    if count < MIN_QUESTS or time < MIN_HOURS:
        print(f"总量不够：{count} 个任务、{time:.0f} 小时，至少要 {MIN_QUESTS} 个、{MIN_HOURS} 小时")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
