"""统计当前内容体量：生存里拿得到多少物品、有多少道工序，按时代列出，并列出拿不到的物品。

先导出，再统计：
    cd client && cargo run --locked -p mw-play --features factory --example content_volume > /tmp/volume.tsv
    python3 -B tools/volume_stats.py /tmp/volume.tsv             # 各时代的物品、工序和新做法
    python3 -B tools/volume_stats.py /tmp/volume.tsv --missing   # 逐件列出拿不到的物品

时代按配方粗分：取全部投入、工位和产物里最高的一档；主金属按时代表直接指定。
"新做法"把档位和材料名抹掉后去重，只换材料或档位的配方不重复计。
"""

from collections import Counter, namedtuple
from pathlib import Path
import re
import sys

ERAS = ("石器", "青铜", "铁器", "蒸汽", "电气", "信息", "智能", "超越")
# 个别系列的编号比时代多（例如储能塔有八层），一律算进最后一个时代。
LAST = len(ERAS) - 1
HAND = ("hand", "workbench")
# 主金属和后期原料属于哪个时代（时代表的约定，配方推不出来）。只管时代，来源仍以导出的为准。
FIXED = {
    "ingot_bronze": 1, "iron_ingot": 2, "ingot_steel": 3, "ingot_brass": 3,
    "ingot_aluminum": 4, "ingot_titanium": 5, "boule_silicon": 5,
    "ingot_tungsten": 6, "ingot_platinum": 7,
    "ore_tungsten": 6, "stellar_particle": 7, "vault_ore_resonite": 5, "vault_ore_resonite_charged": 5,
}
MATERIALS = frozenset(
    "iron copper bronze steel aluminum titanium tungsten platinum tin zinc nickel gold silver lead "
    "chrome chromium brass stellar_alloy stellar stainless wood stone leather oak birch spruce pine "
    "redwood resin red blue green yellow white black orange purple cyan pink gray brown lime magenta "
    "silicon electrum uranium steam solder nichrome".split()
)
Step = namedtuple("Step", "station items fluids out out_fluids")


def keys(text):
    return tuple(k for k in text.split(",") if k)


def read(text):
    """返回（物品键 → 名称与类别，工序，来源）。来源也写成没有工位的工序。"""
    items, steps, sources = {}, [], []
    for line in text.splitlines():
        kind, *cells = line.split("\t")
        if kind == "item":
            items[cells[0]] = (cells[1], cells[2])
        elif kind == "source":
            sources.append(Step(None, keys(cells[2]), (), (cells[0],), ()))
        elif kind == "step":
            station, *rest = cells
            steps.append(Step(None if station in HAND else station, *map(keys, rest)))
        else:
            raise ValueError(f"看不懂的行：{line}")
    return items, steps, sources


def tier(key):
    found = re.search(r"_t(\d)", key or "")
    return int(found.group(1)) if found else 0


def eras(items, steps, sources):
    """反复推演到不再变化，返回（物品 → 时代，流体 → 时代）；不在表里的就是拿不到。"""
    have, fluids = {}, {"water": 0}
    changed = True
    while changed:
        changed = False
        for step in steps + sources:
            need = needs(step, have, fluids)
            if need is None:
                continue
            for key in step.out:
                era = FIXED.get(key, min(max(need, tier(key)), LAST))
                if key in items and have.get(key, 99) > era:
                    have[key], changed = era, True
            for key in step.out_fluids:
                if fluids.get(key, 99) > need:
                    fluids[key], changed = need, True
    return have, fluids


def needs(step, have, fluids):
    """这道工序最早能在哪个时代做；缺料时返回 None。"""
    got = [have.get(k) for k in step.items] + [fluids.get(k) for k in step.fluids]
    if step.station:
        got += [have.get(step.station), tier(step.station)]
    return None if None in got else max(got, default=0)


def shape(key):
    parts = re.sub(r"_t\d+", "_T", key or "手工").split("_")
    return "_".join("M" if p in MATERIALS else p for p in parts)


def template(step):
    return (
        shape(step.station),
        tuple(sorted(map(shape, step.items + step.fluids))),
        tuple(sorted(map(shape, step.out + step.out_fluids))),
    )


def summary(items, steps, sources):
    """每个时代一行：（物品，工序，新做法）。新做法算在它最早出现的时代。"""
    have, fluids = eras(items, steps, sources)
    count = Counter(have.values())
    rows = [[count[i], 0, 0] for i in range(len(ERAS))]
    first = {}
    for step in steps:
        need = needs(step, have, fluids)
        if need is None:
            continue
        out = [have[k] for k in step.out if k in have] + [fluids[k] for k in step.out_fluids]
        era = max(out + [need])
        rows[era][1] += 1
        first[template(step)] = min(era, first.get(template(step), 99))
    for era in first.values():
        rows[era][2] += 1
    return rows


# 生存里本来就不该拿到手的：创造专用的两件、地形里的地热热源、炼钢时才有的两种样子、空岛版专用的刷石机。
NOT_HELD = frozenset(
    "vault_disk_creative creative_source geothermal_vent hot_steel cooling_steel cobble_maker".split()
)


def missing(items, steps, sources):
    """只核对生存物品；[`NOT_HELD`] 里的不计入缺失，也不作为原料。"""
    have, _ = eras(items, steps, sources)
    return [(key, *items[key]) for key in items if key not in have and key not in NOT_HELD]


def blockers(items, steps, sources, least=5):
    """没有任何来源、却挡住很多物品的料：多半是漏登记来源。返回（键，补上后多出几件），多的在前。"""
    have, _ = eras(items, steps, sources)
    made = {k for step in steps + sources for k in step.out}
    roots = {k for step in steps for k in step.items if k in items and k not in made}
    found = []
    for key in sorted(roots):
        more, _ = eras(items, steps, sources + [Step(None, (), (), (key,), ())])
        gain = len(more) - len(have) - 1
        if gain >= least:
            found.append((key, gain))
    return sorted(found, key=lambda row: (-row[1], row[0]))


def unknown_stations(items, steps):
    """工序写了、物品表里却没有的工位；这些工序会整条算不进去。"""
    return sorted({s.station for s in steps if s.station and s.station not in items})


def main(argv):
    if not argv or argv[0].startswith("-"):
        print(__doc__)
        return 2
    data = read(Path(argv[0]).read_text(encoding="utf-8"))
    lost = missing(*data)
    if "--missing" in argv:
        for row in lost:
            print("\t".join(row))
        return 0
    rows = summary(*data)
    print("| 时代 | 拿得到的物品 | 工序 | 新做法 |\n| --- | ---: | ---: | ---: |")
    for name, row in zip(ERAS, rows):
        print(f"| {name} | {row[0]} | {row[1]} | {row[2]} |")
    total = [sum(r[i] for r in rows) for i in range(3)]
    print(f"| 合计 | {total[0]} | {total[1]} | {total[2]} |")
    print(f"\n登记 {len(data[0])} 件，生存里拿不到 {len(lost)} 件。")
    for key, gain in blockers(*data):
        print(f"没有来源却挡住 {gain} 件：{key}（{data[0][key][0]}）。先查是不是漏登记来源。")
    if lost_stations := unknown_stations(data[0], data[1]):
        print(f"工位不在物品表里，相关工序没算进去：{'、'.join(lost_stations)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
