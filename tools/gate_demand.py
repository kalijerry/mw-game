"""从跃迁门点火和首航反推主线要做多少东西、跑多少台时，生成 demand.md。

    cd client && cargo run --locked -p mw-play --features factory --example gate_demand > /tmp/demand.tsv
    python3 -B tools/gate_demand.py /tmp/demand.tsv                 # 打印报告
    python3 -B tools/gate_demand.py /tmp/demand.tsv --write         # 写入文档
    python3 -B tools/gate_demand.py /tmp/demand.tsv --item 键       # 查一样料的展开

不在导出里的目标和做法写在本文件开头，测试会对照源码。
"""

from pathlib import Path
import math
import re
import sys

import gate_demand_model as model
import gate_demand_projects as projects
import gate_demand_report as report
from lang_tables import read_lang

ROOT = Path(__file__).resolve().parent.parent
DOC = ROOT / "docs/design/content/volume/demand.md"

# 点火：核心、十二件扇区件（按全甲档算）、燃料，以及吊装和单独试缺了就停的吊机与冷源（四个方位各一）。
GATE = {
    "warp_gate_core": 1,
    "warp_sector_bearing_a": 4,
    "warp_sector_power_a": 4,
    "warp_sector_control_a": 4,
    "star_core_fuel": 10,
    "gate_crane": 4,
    "gate_chiller": 4,
}
# 首航合同（crates/mw-endgame/src/warp_gate/voyage.rs 第 0 级）。
VOYAGE = {"plate_steel": 64, "profile_aluminum": 32}
# 三种规模：每种机器 1 台；最忙的工位 4 台、其余按比例配；整厂按最忙工位 16 台配。
SCALES = (("每种一台", None), ("按 4 台配平", 4), ("整厂（按 16 台配平）", 16))


def fluid_names():
    text = read_lang("zh_cn")
    found = re.findall(r"^play\.fluid\.(\w+) = (.+)$", text, re.M)
    return {f"fluid:{key}": value.strip() for key, value in found}


def load(text):
    data = model.parse(text)
    data = model.mainline(data)
    data.names.update(fluid_names())
    data, eras = projects.join(data, projects.orders())
    return data, model.natural(data), eras


def hours(data, plan):
    """各工位的机器工时（小时）。"""
    out = {}
    for i, n in plan.batches.items():
        way = data.ways[i]
        if way.station and way.ms:
            out[way.station] = out.get(way.station, 0.0) + n * way.ms / 3.6e6
    return out


def fleet(busy, peak):
    """按最忙工位 peak 台配平后各工位的台数；peak 为空时每种一台。"""
    if peak is None:
        return {s: 1 for s in busy}
    top = max(busy.values())
    return {s: max(1, math.ceil(peak * h / top - 1e-9)) for s, h in busy.items()}


def machines(data, plan, counts):
    """建这些机器要的整机和厂房终端，件数随台数走；厂房外壳和配套组件没算。"""
    want = {}
    for i in plan.batches:
        way = data.ways[i]
        if way.station in counts:
            want[way.station] = counts[way.station]
        if way.terminal:
            want[way.terminal] = max(want.get(way.terminal, 0), 1)
    return want


def scale(data, raws, pick, targets, peak):
    """一种规模：先按目标算工时定台数，把造机器的料并进目标，反复到台数不再变。"""
    plan = model.solve(data, raws, pick, targets)
    build = {}
    for _ in range(4):
        counts = fleet(hours(data, plan), peak)
        want = machines(data, plan, counts)
        if want == build:
            break
        build = want
        total = dict(targets)
        for key, n in build.items():
            total[key] = total.get(key, 0) + n
        plan = model.solve(data, raws, pick, total)
    busy = hours(data, plan)
    counts = fleet(busy, peak)
    longest = max((h / counts[s] for s, h in busy.items()), default=0.0)
    return plan, sum(counts.values()), longest


def without_compression(data, raws, targets):
    """把致密核的压缩倍数当成 1 再算一遍，看总量有多少是靠倍数堆出来的。"""
    plain = [
        w._replace(inputs={k: 1 for k in w.inputs}) if w.station in ("dense_compressor", "dense_press") else w
        for w in data.ways
    ]
    flat = data._replace(ways=plain)
    return flat, model.solve(flat, raws, model.choose(flat, raws, "material"), targets)


def with_halls(data, raws, pick, targets):
    """主线目标之上，再备齐建厂的料：每种机器一台、每座用到的厂房按图纸盖一座。

    厂房方块本身可能又要别的机器和厂房，反复到清单不再变。
    """
    plan = model.solve(data, raws, pick, targets)
    build = {}
    for _ in range(6):
        want = machines(data, plan, dict.fromkeys(hours(data, plan), 1))
        halls = sorted({k for k in want if k in data.halls})
        for terminal in halls:
            for key, n in data.halls[terminal].items():
                want[key] = want.get(key, 0) + n
        if want == build:
            break
        build = want
        total = dict(targets)
        for key, n in build.items():
            total[key] = total.get(key, 0) + n
        plan = model.solve(data, raws, pick, total)
    return report.Built(plan, halls, build)


def study(text):
    data, raws, eras = load(text)
    targets = {**GATE, **eras}
    for key, n in VOYAGE.items():
        targets[key] = targets.get(key, 0) + n
    routes = {}
    for mode in ("material", "time"):
        pick = model.choose(data, raws, mode)
        plan = model.solve(data, raws, pick, targets)
        sizes = [(name, *scale(data, raws, pick, targets, peak)) for name, peak in SCALES]
        built = with_halls(data, raws, pick, targets)
        routes[mode] = report.Route(pick, plan, sizes, built)
    return report.Study(data, raws, targets, routes, without_compression(data, raws, targets))


def main(argv):
    if not argv or argv[0].startswith("-"):
        print(__doc__)
        return 2
    found = study(Path(argv[0]).read_text(encoding="utf-8"))
    if "--item" in argv:
        key = argv[argv.index("--item") + 1]
        pick = found.routes["material"].pick
        plan = model.solve(found.data, found.raws, pick, {key: 1})
        for i, n in plan.batches.items():
            way = found.data.ways[i]
            print(f"{n:g}\t{way.station or '手工'}\t{way.inputs} -> {way.outputs}")
        print("原料", plan.raw)
        return 0
    text = report.render(found)
    if "--write" in argv:
        DOC.write_text(text, encoding="utf-8")
        print(f"已写入 {DOC}")
    else:
        print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
