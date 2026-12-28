"""把时代大工程接进主线推算：清单当成一次性的目标，工艺图纸要先做完工程才加印得出。

大工程和它的分项用 `era:`、`lot:` 开头的虚拟键表示，只在推算里出现。
"""

import json
from pathlib import Path

import gate_demand_model as model

ORDERS = Path(__file__).resolve().parent.parent / "crates/mw-content/data/contracts/eras.json"


def orders():
    return json.loads(ORDERS.read_text(encoding="utf-8"))["contracts"]


def once(inputs, key, count=1):
    return model.Way("project", None, None, inputs, {key: count}, 0, 0, key)


def plans(contract):
    """这份合同结给的工艺图纸。"""
    return [k for phase in contract["phases"] for k in phase["reward"] if k.startswith("era_plan_")]


def after(contract):
    """要先做完的工程：用量是零，只管先后。"""
    return {f"era:{key}": 0.0 for key in contract["requires"]}


def join(data, contracts):
    """返回（加上大工程的数据，绕不开的大工程各一份）。图纸没有被任何做法用到的工程不算必做。"""
    used = {k for w in data.ways for k in w.inputs}
    names, ways, targets = dict(data.names), list(data.ways), {}
    for contract in contracts:
        inputs = after(contract)
        for phase in contract["phases"]:
            for lot in phase["lots"]:
                specs = [spec["items"] for spec in lot["specs"]]
                if contract["kind"] != "project":
                    inputs.update(specs[0])
                    continue
                key = f"lot:{contract['id']}/{lot['id']}"
                names[key] = key
                inputs[key] = 1.0
                ways += [once({k: float(n) for k, n in spec.items()}, key) for spec in specs]
        if contract["kind"] == "project":
            key = f"era:{contract['id']}"
            names[key] = key
            ways.append(once(inputs, key))
            if used.intersection(plans(contract)):
                targets[key] = 1
        else:
            ways += [once(inputs, key) for key in plans(contract)]
    return data._replace(names=names, ways=ways), targets
