"""把主线需求的推算结果按时代汇总成 Markdown。"""

from collections import namedtuple

import gate_demand_model as model
import volume_stats

Route = namedtuple("Route", "pick plan sizes built")
Built = namedtuple("Built", "plan halls want")
Study = namedtuple("Study", "data raws targets routes flat")

MODES = (("material", "原料最省"), ("time", "机时最省"))
# 一样必经料的总量一台机器几分钟就做完，算偏薄。
THIN_MINUTES = 5


def eras(data):
    """物品和流体各自最早能在哪个时代拿到，按 volume_stats 的同一套规则。"""
    steps, items = [], {k: (v, "") for k, v in data.names.items()}
    for way in data.ways:
        solid = tuple(k for k in way.inputs if not k.startswith("fluid:"))
        wet = tuple(k[6:] for k in way.inputs if k.startswith("fluid:"))
        out = tuple(k for k in way.outputs if not k.startswith("fluid:"))
        drain = tuple(k[6:] for k in way.outputs if k.startswith("fluid:"))
        steps.append(volume_stats.Step(way.station, solid, wet, out, drain))
    sources = []
    for key, list_ in data.sources.items():
        for way, needs in list_:
            if way in ("World", "Mine", "Interact"):
                sources.append(volume_stats.Step(None, needs, (), (key,), ()))
    sources += [volume_stats.Step(None, (), (), (k,), ()) for k in data.raws]
    wet_raws = tuple(k[6:] for k in model.natural(data) if k.startswith("fluid:"))
    sources.append(volume_stats.Step(None, (), (), (), wet_raws))
    have, fluids = volume_stats.eras(items, steps, sources)
    return {**have, **{f"fluid:{k}": v for k, v in fluids.items()}}


def name(data, key):
    if key.startswith("fluid:"):
        return data.names.get(key, key[6:]) + "（升）"
    return data.names.get(key, key)


def table(head, rows):
    lines = ["| " + " | ".join(head) + " |", "|" + " --- |" * len(head)]
    lines += ["| " + " | ".join(str(c) for c in row) + " |" for row in rows]
    return "\n".join(lines) + "\n"


def num(value):
    return f"{value:,.0f}" if value >= 10 else f"{value:.2g}"


def split(study, mode):
    """按做法产物的时代分桶。"""
    data, route = study.data, study.routes[mode]
    when = eras(data)
    buckets = [
        {"ms": 0.0, "energy": 0.0, "crafts": 0.0, "stations": set(), "ways": [], "raw": {}, "made": {}}
        for _ in volume_stats.ERAS
    ]
    for i, n in route.plan.batches.items():
        way = data.ways[i]
        if way.kind == "project":
            continue
        b = buckets[when.get(way.primary, volume_stats.LAST)]
        b["ways"].append(way)
        b["energy"] += n * way.energy
        if way.station:
            b["ms"] += n * way.ms
            b["stations"].add(way.station)
        else:
            b["crafts"] += n
        for key, q in way.outputs.items():
            if route.pick.get(key) is way:
                b["made"][key] = (n * q, n * way.ms, way)
        for key, q in way.inputs.items():
            if key in study.raws:
                b["raw"][key] = b["raw"].get(key, 0.0) + n * q
    return buckets


def advice(study, key, way, count):
    """按这样料的现状给出加深方向。"""
    if way.station is None:
        return "手工一步：改成机器工序，前面加一道备料"
    if len(way.inputs) <= 1:
        return "单一投料一步出：拆成两三道，加一种辅料"
    if count <= 4:
        return "总量只有几件：让下游一台设备多用几件，或做成成套件"
    if sum(1 for w in study.data.ways if w.primary == key) == 1:
        return "只有一条路线：加一条更省料但步骤多的支链"
    return "路线够但批量小：提高下游用量，让它值得单独建线"


def totals(data, plan):
    busy = sum(n * data.ways[i].ms for i, n in plan.batches.items() if data.ways[i].station)
    return num(sum(plan.raw.values())), num(busy / 3.6e6)


def render(study):
    data = study.data
    out = [
        "# 主线需求推算",
        "",
        "本文件由 `tools/gate_demand.py` 从配方表生成，不手改。口径：",
        "",
        "- 终点是跃迁门点火和首航合同，加上图纸挡着下一时代的大工程各一次；只算主线必经，支线不计。",
        "- 从世界里挖得到、舀得到的算原料；同一样料有多条路线时分别给出原料最省和机时最省。",
        "- 回收料和催化剂按净消耗算；副产物先抵扣后面的需求；分级设备按满产算。",
        "- 路线按单件估价挑选，是实际做得出的一种省法，不保证全局最优。",
        "- 机器台数按工位计；造机器的料只算整机和厂房终端。首航只计合同货物，星核燃料按点火的 10 份计。",
        "- 机时是机器开动的时间，不是玩家时长。**没计入**：盖厂房外壳和配套组件、走路、设计布局、"
        "等电、调试、试错。",
        f"- “偏薄”指这样料在主线上的总量，一台机器不到 {THIN_MINUTES} 分钟就做完。",
        "- 时间按“最忙工位机时 ÷ 台数”算，是流水并行下的下限。",
        "",
        "## 总量",
        "",
    ]
    rows = []
    for mode, title in MODES:
        route = study.routes[mode]
        busy = sum(n * data.ways[i].ms for i, n in route.plan.batches.items() if data.ways[i].station)
        energy = sum(n * data.ways[i].energy for i, n in route.plan.batches.items())
        rows.append([title, num(sum(route.plan.raw.values())), num(busy / 3.6e6), num(energy)])
    out.append(table(["路线", "原料（件＋升）", "机时（小时）", "耗电"], rows))
    out += ["## 连建厂的料一起算", ""]
    out += ["主线目标，加上每种机器一台、每座用到的厂房按图纸（方块最少的一张）盖一座。"
            "大型单机的结构方块不在图纸里，没算。", ""]
    rows = []
    for mode, title in MODES:
        built = study.routes[mode].built
        lost = model.unmakeable(built.plan, study.raws, study.routes[mode].pick)
        rows.append([title, len(built.halls), num(sum(built.want.values())), *totals(data, built.plan), len(lost)])
    out.append(table(["路线", "厂房座数", "机器与方块件数", "原料（件＋升）", "机时（小时）", "做不出的料"], rows))
    built = study.routes["material"].built
    rows = [
        [name(data, t), f"`{t}`", num(sum(data.halls[t].values())), len(data.halls[t])]
        for t in built.halls
    ]
    out.append(table(["厂房", "终端", "图纸方块数", "方块种类"], rows))
    lost = model.unmakeable(built.plan, study.raws, study.routes["material"].pick)
    if lost:
        out += ["建厂清单里展不开的：" + "、".join(f"{name(data, k)}（`{k}`）" for k in lost) + "。", ""]
    out += ["## 总量有多少来自致密核的压缩倍数", ""]
    rows = [
        ["现状", *totals(data, study.routes["material"].plan)],
        ["致密核按一份料压一枚", *totals(*study.flat)],
    ]
    out.append(table(["算法（原料最省路线）", "原料（件＋升）", "机时（小时）"], rows))
    out += ["## 三种规模", ""]
    rows = []
    for mode, title in MODES:
        for label, plan, count, longest in study.routes[mode].sizes:
            rows.append([title, label, count, num(sum(plan.raw.values())), num(longest)])
    out.append(table(["路线", "规模", "机器台数", "原料（含造机器）", "跑完要几小时"], rows))
    buckets = split(study, "material")
    out += ["## 各时代（原料最省路线）", ""]
    rows = []
    for era, b in zip(volume_stats.ERAS, buckets):
        rows.append(
            [era, num(b["ms"] / 3.6e6), num(b["energy"]), num(sum(b["raw"].values())),
             len(b["stations"]), len(b["ways"]), num(b["crafts"])]
        )
    out.append(table(["时代", "机时（小时）", "耗电", "开采量", "机器种类", "工序", "手工次数"], rows))
    for era, b in zip(volume_stats.ERAS, buckets):
        if not b["ways"]:
            continue
        out += [f"### {era}", ""]
        top = sorted(b["raw"].items(), key=lambda kv: (-kv[1], kv[0]))[:8]
        if top:
            out += ["主要原料：" + "、".join(f"{name(data, k)} {num(v)}" for k, v in top) + "。", ""]
        thin = sorted(
            (ms, key, count, way)
            for key, (count, ms, way) in b["made"].items()
            if ms < THIN_MINUTES * 60_000
        )
        if not thin:
            continue
        out += [f"偏薄 {len(thin)} 样，最薄十样：", ""]
        rows = [
            [name(data, k), f"`{k}`", num(c), num(ms / 1000) if w.station else "手工", advice(study, k, w, c)]
            for ms, k, c, w in thin[:10]
        ]
        out.append(table(["料", "键", "总量", "单机秒", "加深方向"], rows))
    plan = study.routes["material"].plan
    lost = model.unmakeable(plan, study.raws, study.routes["material"].pick)
    used = [k for k in model.LEAKS if plan.need.get(k, 0) > 0]
    out += ["## 主线绕不开的支线原料", ""]
    rows = [f"- {name(data, k)}（`{k}`）{num(plan.need[k])}" for k in used]
    out += ["\n".join(rows) or "没有。", ""]
    loops = model.gain_loops(data)
    out += ["## 越做越多的单投料环", ""]
    out += ["料沿着这些做法绕一圈会变多。推算时不许用环省料；深度开采类的取料环也会列在这里。", ""]
    rows = [[f"{g:.2f}", " → ".join(name(data, k) for k in (*p, p[0]))] for g, p in loops]
    out.append(table(["一圈倍率", "环"], rows) if rows else "没有。\n")
    out += ["## 展开里做不出的料", ""]
    out.append("\n".join(f"- {name(data, k)}（`{k}`）" for k in lost) if lost else "没有。")
    return "\n".join(out).rstrip() + "\n"
