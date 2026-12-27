"""主线需求推算的数据与求解：读 gate_demand 示例的导出，选做法，按净消耗展开。

只用标准库。物品按件、流体按升（键前加 `fluid:`）。
"""

from collections import defaultdict, namedtuple

Way = namedtuple("Way", "kind station terminal inputs outputs ms energy primary")
Data = namedtuple("Data", "names ways raws sources halls")
Plan = namedtuple("Plan", "batches need raw")

HAND = ("hand", "workbench")
# 和 client/play/tests/era_parts/main.rs 的支线前缀一致，测试会核对。
SIDE = tuple(
    "infusion_ brew_ ritual_ harmony_ inscri potion_ charm_ resonance_crystal bee_ comb_ "
    "wild_hive apiary pollen hive_ produce_ syrup_ culture_ vault_growth rift_ cinder_ "
    "sanctum_ specialty_ reef_ ruin_ volcanic_glass cooled_basalt deep_crystal".split()
)


def goods(cell, fluid=False):
    out = {}
    for part in cell.split(",") if cell else ():
        key, _, count = part.rpartition("*")
        key = f"fluid:{key}" if fluid else key
        out[key] = out.get(key, 0) + int(count) / (1000 if fluid else 1)
    return out


def net(kind, station, terminal, inputs, outputs, ms, energy):
    """同一道工序又吃又吐的料按净值记（催化剂、回用液）。"""
    primary = next(iter(outputs), None)
    inputs, outputs = dict(inputs), dict(outputs)
    for key in [k for k in inputs if k in outputs]:
        both = min(inputs[key], outputs[key])
        for side in (inputs, outputs):
            side[key] -= both
            if side[key] <= 1e-12:
                del side[key]
    if primary not in outputs:
        primary = next(iter(outputs), None)
    return Way(kind, station, terminal, inputs, outputs, ms, energy, primary)


def parse(text):
    names, ways, raws, sources = {}, [], set(), defaultdict(list)
    halls = {}
    for line in text.splitlines():
        kind, *c = line.split("\t")
        if kind == "item":
            names[c[0]] = c[1]
        elif kind == "raw":
            raws.add(c[0])
        elif kind == "source":
            sources[c[0]].append((c[1], tuple(k for k in c[2].split(",") if k)))
        elif kind == "hall":
            terminal, _, blocks = c
            # 图纸里亮着的灯要的还是灯本身。
            found = {}
            for key, n in goods(blocks).items():
                key = key.removesuffix("_lit")
                found[key] = found.get(key, 0) + n
            # 同一种厂房有几张图纸时取方块最少的那张。
            if terminal not in halls or sum(found.values()) < sum(halls[terminal].values()):
                halls[terminal] = found
        elif kind == "recipe":
            station = None if c[0] in HAND else c[0]
            out = {c[1]: int(c[2])}
            ways.append(net(kind, station, None, goods(c[5]), out, int(c[3]), int(c[4])))
        elif kind == "fluid":
            station, items_in, fluids_in, items_out, fluids_out, ms, energy = c
            inputs = {**goods(items_in), **goods(fluids_in, True)}
            outputs = {**goods(items_out), **goods(fluids_out, True)}
            ways.append(net(kind, station, None, inputs, outputs, int(ms), int(energy)))
        elif kind == "plant":
            block, terminal, items_in, fluids_in, items_out, fluids_out, ms, power = c
            inputs = {**goods(items_in), **goods(fluids_in, True)}
            outputs = {**goods(items_out), **goods(fluids_out, True)}
            energy = int(power) * int(ms) / 1000
            ways.append(net(kind, block, terminal or None, inputs, outputs, int(ms), energy))
        else:
            raise ValueError(f"看不懂的行：{line}")
    ways = [w for w in ways if w.outputs]
    return Data(names, ways + leftovers(ways, sources), raws, dict(sources), halls)


# 只登记成附带产物的工业料：灰、锯末、烟尘、尾砂、钴粉、雄黄。
LEFTOVERS = ("ash_plant", "sawdust", "soot", "tailings", "powder_cobalt", "realgar")


def leftovers(ways, sources):
    """附带产物没有单独的做法：按一份投料出一份算，不计机时。

    导出里没有它们的产量，所以用料是估数；有正式做法的不走这里。
    """
    made = {k for w in ways for k in w.outputs}
    return [
        net("leftover", None, None, dict.fromkeys(inputs, 1.0), {key: 1}, 0, 0)
        for key, found in sources.items()
        if key in LEFTOVERS and key not in made
        for way, inputs in found
        if way == "Plant" and inputs
    ]


# 只有农牧支线才有的流体：没有别的做法，但不能当成世界里现成的。
FARM_FLUIDS = ("fluid:fresh_milk", "fluid:ethanol")
# 主线实际绕不开的支线原料：去掉任何一样，跃迁门就展不开。报告里单列，测试会核对。
LEAKS = ("specialty_red_crystal",)


def mainline(data):
    """去掉支线（魔法、养蜂、农牧、探险）的做法和原料：支线不是通关必做。"""

    def side(key):
        return bool(key) and key not in LEAKS and key.startswith(SIDE)

    ways = [w for w in data.ways if not any(map(side, (w.station, *w.inputs, *w.outputs)))]
    raws = {k for k in data.raws if not side(k)}
    sources = {k: v for k, v in data.sources.items() if not side(k)}
    return Data(data.names, ways, raws, sources, data.halls)


def natural(data):
    """世界里直接拿得到的料：地形掉落、矿脉，以及没有任何做法却有来源的东西。"""
    made = {k for w in data.ways for k in w.outputs}
    found = set(data.raws)
    for key, list_ in data.sources.items():
        for way, _ in list_:
            if way == "World" or (way in ("Interact", "Mine") and key not in made):
                found.add(key)
    used = {k for w in data.ways for k in w.inputs}
    found |= {k for k in used - made if k.startswith("fluid:") and k not in FARM_FLUIDS}
    return found


def choose(data, raws, mode):
    """每样料选一条做法：mode 为 "material" 时原料最少，为 "time" 时机器工时最少。

    有把它当首要产物的做法时优先用；那条路走不通才从别人的副产物里取。
    """
    firsts = {w.primary for w in data.ways}
    cost = {k: (1.0 if mode == "material" else 1e-6) for k in raws}
    pick, strict = {}, True
    for _ in range(400):
        moved = False
        for way in data.ways:
            total = 0.0
            for key, n in way.inputs.items():
                if key not in cost:
                    break
                total += cost[key] * n
            else:
                total += 1e-3 if mode == "material" else way.ms / 1000 + 1e-3
                for key, n in way.outputs.items():
                    secondary = key != way.primary and key in firsts
                    if key in raws or (secondary and (strict or key in pick)):
                        continue
                    cheaper = total / n < cost.get(key, float("inf")) * (1 - 1e-9)
                    if cheaper and not depends(pick, way.inputs, key):
                        cost[key], pick[key], moved = total / n, way, True
        if not moved:
            if not strict:
                break
            strict = False
    return pick


def depends(pick, start, target):
    """已选做法里，做 start 这些料是否（间接）要用到 target；要用就不能再这么选，否则成环。"""
    todo, seen = list(start), set()
    while todo:
        key = todo.pop()
        if key == target:
            return True
        if key not in seen:
            seen.add(key)
            way = pick.get(key)
            todo += way.inputs if way else ()
    return False


def gain_loops(data):
    """只投一样料的做法首尾相接后越做越多的环。返回（倍率，环上的料），每组料只报一次。"""
    edges = defaultdict(list)
    for way in data.ways:
        if len(way.inputs) == 1:
            ((source, used),) = way.inputs.items()
            for key, made in way.outputs.items():
                edges[source].append((key, made / used))
    found = {}
    for start in sorted(edges):
        stack = [(start, 1.0, (start,))]
        while stack:
            key, gain, path = stack.pop()
            for nxt, ratio in edges.get(key, ()):
                if nxt == start and gain * ratio > 1 + 1e-9:
                    group = frozenset(path)
                    if gain * ratio > found.get(group, (0, ()))[0]:
                        found[group] = (gain * ratio, path)
                elif nxt > start and nxt not in path and len(path) < 5:
                    stack.append((nxt, gain * ratio, (*path, nxt)))
    return sorted(found.values(), key=lambda row: (-row[0], row[1]))


def recyclers(data, pick):
    """吃"只有副产物才有的料"的做法：有余料时优先用它回收。"""
    firsts = {w.primary for w in data.ways}
    by_product = {k for w in data.ways for k in w.outputs if k not in firsts}
    found = defaultdict(list)
    for way in data.ways:
        spent = [k for k in way.inputs if k in by_product]
        if spent and way is not pick.get(way.primary):
            found[way.primary].append((way, spent[0]))
    return found


def order(data, pick, back, targets):
    """从目标往下排：一样料尽量排在要用它的料、以及顺带产出它的料后面。"""
    done, out = set(), []
    for root in [*sorted(targets), *sorted(data.raws)]:
        stack = [(root, False)]
        while stack:
            key, below = stack.pop()
            if below:
                out.append(key)
            elif key not in done:
                done.add(key)
                stack.append((key, True))
                way = pick.get(key)
                # 投料和副产物都排在它后面，轮到它们时副产物已经记在账上。
                more = [*way.inputs, *(k for k in way.outputs if k != key)] if way else []
                for other, spent in back.get(key, ()):
                    more += [k for k in other.inputs if k != spent]
                stack += [(k, False) for k in more]
    return out[::-1]


def solve(data, raws, pick, targets, rounds=200):
    """按净消耗求各做法的批次：已经产出的副产物先抵扣，有废料可回收就先回收，余下的才开新批。

    需求和产出只增不减，逐轮补缺口直到补齐；回收环的缺口每轮按比例缩小。
    """
    back = recyclers(data, pick)
    index = {id(w): i for i, w in enumerate(data.ways)}
    batches = defaultdict(float)
    need = defaultdict(float, targets)
    supply = defaultdict(float)

    def run(way, n):
        batches[index[id(way)]] += n
        for key, q in way.inputs.items():
            need[key] += n * q
        for key, q in way.outputs.items():
            supply[key] += n * q

    keys = order(data, pick, back, targets)
    for _ in range(rounds):
        moved = False
        for key in keys:
            left = need[key] - supply[key]
            if left <= 1e-6 or key in raws:
                continue
            for other, spent in back.get(key, ()):
                free = max(0.0, supply[spent] - need[spent])
                n = min(left / other.outputs[key], free / other.inputs[spent])
                if n > 1e-9:
                    run(other, n)
                    left -= n * other.outputs[key]
                    moved = True
            way = pick.get(key)
            if way is not None and left > 1e-6:
                run(way, left / way.outputs[key])
                moved = True
        if not moved:
            break
    else:
        raise RuntimeError("展开不收敛：有增殖回路")
    raw = {k: need[k] for k in raws if need.get(k, 0) > 0}
    return Plan(dict(batches), dict(need), raw)


def unmakeable(plan, raws, pick):
    return sorted(k for k, v in plan.need.items() if v > 0 and k not in raws and k not in pick)
