"""主线需求推算：手算的小链要和工具一致，写死的清单要和源码一致。"""

from pathlib import Path
import re
import unittest

import gate_demand
import gate_demand_model as model
import gate_demand_projects as projects

ROOT = Path(__file__).resolve().parent.parent


def recipe(station, out, count, inputs, ms=1000):
    return f"recipe\t{station}\t{out}\t{count}\t{ms}\t0\t{inputs}"


def run(lines, targets):
    data = model.parse("\n".join(lines))
    raws = model.natural(data)
    pick = model.choose(data, raws, "material")
    plan = model.solve(data, raws, pick, targets)
    ms = {}
    for i, n in plan.batches.items():
        station = data.ways[i].station
        ms[station] = ms.get(station, 0) + n * data.ways[i].ms
    return plan, ms


class HandChains(unittest.TestCase):
    def test_straight_chain(self):
        # 6 块板 ← 4 批压制每批 3 锭给 2 板 → 9 锭 ← 9 矿的两倍。
        lines = [
            "raw\tore",
            recipe("furnace", "ingot", 1, "ore*2", 500),
            recipe("press", "plate", 2, "ingot*3", 2000),
        ]
        plan, ms = run(lines, {"plate": 6})
        self.assertAlmostEqual(plan.raw["ore"], 18)
        self.assertAlmostEqual(ms["press"], 6000)
        self.assertAlmostEqual(ms["furnace"], 4500)

    def test_byproduct_covers_part_of_the_demand(self):
        # 裂解一批出 1 升轻油和 1 升气；要 4 升轻油、6 升气：裂解 4 批，气只差 2 升另开。
        lines = [
            "fluid\tcracker\t\toil*2000\t\tlight*1000,gas*1000\t1000\t0",
            "fluid\tgasifier\t\toil*3000\t\tgas*1000\t1000\t0",
        ]
        plan, ms = run(lines, {"fluid:light": 4, "fluid:gas": 6})
        self.assertAlmostEqual(plan.raw["fluid:oil"], 4 * 2 + 2 * 3)
        self.assertAlmostEqual(ms["gasifier"], 2000)

    def test_recovery_cycle_counts_net_consumption(self):
        # 每批产品用 10 份催化剂、吐 9 份废剂；废剂 9 份回收成 9 份催化剂，只需补 1 份。
        lines = [
            "raw\tore",
            "plant\treactor\t\tcat*10,ore*1\t\tproduct*1,spent*9\t\t1000\t0",
            recipe("regen", "cat", 9, "spent*9"),
            recipe("mixer", "cat", 1, "ore*5"),
        ]
        plan, _ = run(lines, {"product": 8})
        self.assertAlmostEqual(plan.raw["ore"], 8 + 8 * 5, places=4)

    def test_catalyst_returned_by_the_same_step_is_netted(self):
        lines = ["raw\tore", "plant\tr\t\tcat*4,ore*1\t\tproduct*1,cat*3\t\t1000\t0"]
        way = model.parse("\n".join(lines)).ways[0]
        self.assertEqual((way.inputs["cat"], "cat" in way.outputs), (1, False))

    def test_leftover_ash_counts_as_makeable_but_farm_fluid_does_not(self):
        # 草木灰只登记成烧原木的附带产物；牛奶没有做法，也不能当成世界里现成的。
        lines = [
            "raw\tlog",
            "source\tash_plant\tPlant\tlog",
            recipe("kiln", "glaze", 1, "ash_plant*2"),
            "fluid\tvat\t\tfresh_milk*1000\tcheese*1\t\t1000\t0",
        ]
        plan, _ = run(lines, {"glaze": 3})
        self.assertAlmostEqual(plan.raw["log"], 6)
        self.assertNotIn("fluid:fresh_milk", model.natural(model.parse("\n".join(lines))))

    def test_dupe_loop_is_reported_and_not_used(self):
        lines = [
            "raw\tore",
            recipe("furnace", "ingot", 1, "ore*1"),
            recipe("mill", "plate", 5, "ingot*4"),
            recipe("crusher", "dust", 1, "plate*1"),
            recipe("furnace", "ingot", 1, "dust*1"),
        ]
        data = model.parse("\n".join(lines))
        self.assertAlmostEqual(model.gain_loops(data)[0][0], 1.25)
        plan, _ = run(lines, {"plate": 5})
        self.assertAlmostEqual(plan.raw["ore"], 4)


class Projects(unittest.TestCase):
    LINES = [
        "raw\tore",
        "raw\tpaper",
        recipe("press", "plate", 1, "ore*2"),
        recipe("mill", "beam", 1, "ore*1"),
        recipe("bench", "stepper", 1, "ore*1,era_plan_next*1"),
    ]
    ORDERS = [
        {
            "id": "yard",
            "kind": "project",
            "requires": [],
            "phases": [
                {
                    "lots": [{"id": "frame", "specs": [{"items": {"plate": 8}}, {"items": {"beam": 6}}]}],
                    "reward": {"era_plan_next": 1},
                }
            ],
        },
        {
            "id": "print",
            "kind": "small",
            "requires": ["yard"],
            "phases": [{"lots": [{"id": "a", "specs": [{"items": {"paper": 4}}]}], "reward": {"era_plan_next": 1}}],
        },
    ]

    def test_project_is_done_once_and_the_plan_is_printed(self):
        # 工程一次收 6 根便宜的梁；三台设备各要一张图纸，每张 4 张纸，工程不重做。
        data, eras = projects.join(model.parse("\n".join(self.LINES)), self.ORDERS)
        self.assertEqual(eras, {"era:yard": 1})
        raws = model.natural(data)
        pick = model.choose(data, raws, "material")
        plan = model.solve(data, raws, pick, {"stepper": 3, **eras})
        self.assertAlmostEqual(plan.raw["ore"], 3 + 6)
        self.assertAlmostEqual(plan.raw["paper"], 12)

    def test_project_nobody_waits_for_is_not_a_target(self):
        data = model.parse("\n".join(self.LINES[:4]))
        self.assertEqual(projects.join(data, self.ORDERS)[1], {})


class SourceLists(unittest.TestCase):
    def test_side_prefixes_match_the_reachability_test(self):
        text = (ROOT / "client/play/tests/era_parts/main.rs").read_text(encoding="utf-8")
        block = re.search(r"const SIDE: &\[&str\] = &\[(.*?)\];", text, re.S).group(1)
        self.assertEqual(tuple(re.findall(r'"(\w+)"', block)), model.SIDE)

    def test_first_voyage_matches_the_contract(self):
        path = ROOT / "crates/mw-endgame/src/warp_gate/voyage.rs"
        text = path.read_text(encoding="utf-8")
        first = re.search(r"0 => &\[(.*?)\]", text).group(1)
        found = {k: int(n) for k, n in re.findall(r'\("(\w+)", (\d+)\)', first)}
        self.assertEqual(found, gate_demand.VOYAGE)


if __name__ == "__main__":
    unittest.main()
