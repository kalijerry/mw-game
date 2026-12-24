import json
import unittest
from pathlib import Path

from pack_creature_models import creature_models
from pack_creature_plans import PLANS, build
from pack_fauna import PALETTE, records, tiles

ROOT = Path(__file__).resolve().parent.parent
SAMPLES = {
    "quadruped": {"leg": 16, "leg_w": 4, "body": [7, 13, 12], "neck": [6, 2], "head": [5, 9, 8],
                  "muzzle": [3, 4, 4], "ears": "pointed", "horns": "antlers", "tail": "bushy",
                  "extras": ["belly", "mane", "hump", "stripes", "spots", "shell", "trunk", "socks",
                             "ruff", "eyepatch", "mask", "face_stripe", "shoulders", "back_stripe", "quills"]},
    "bird": {"leg": 10, "body": [6, 10, 8], "neck": 8, "head": [3, 6, 5], "beak": [2, 4],
             "tail": "fan", "wing": "dark", "chest": "under", "extras": ["crest"]},
    "frog": {"leg": 4, "body": [6, 7, 6]},
    "crab": {"leg": 4, "body": [10, 5, 7], "claw": 6, "extras": ["fan"]},
    "upright": {"leg": 14, "body": [7, 22, 6], "head": [5, 9, 8], "ear_h": 6},
    "ape": {"leg": 9, "arm": 20, "body": [7, 17, 5], "head": [6, 10, 8]},
    "snail": {"body": [4, 4, 10], "shell": 6},
}


def well_formed(test, parts):
    names = [p["name"] for p in parts]
    test.assertEqual(len(names), len(set(names)), "duplicate part names")
    for p in parts:
        test.assertTrue(all(a < b for a, b in zip(p["from"], p["to"])), p)
        test.assertGreaterEqual(p["from"][1], -0.5, p)


class FaunaData(unittest.TestCase):
    def test_every_plan_lays_out_boxes(self):
        self.assertEqual(set(SAMPLES), set(PLANS))
        for plan, shape in SAMPLES.items():
            well_formed(self, build({"plan": plan, **shape})[-1])

    def test_the_neck_turns_about_its_foot(self):
        shape = {"plan": "quadruped", **SAMPLES["quadruped"], "neck": [40, 8]}
        _, neck, *_, parts = build(shape)
        body = next(p for p in parts if p["name"] == "body")
        self.assertLess(neck[0], body["to"][1])

    def test_long_legs_swing_less_and_wings_hinge_on_the_body(self):
        models = creature_models()["models"]
        self.assertLess(models["giraffe"]["swing"], 0.6)
        self.assertEqual(models["squirrel"]["swing"], 1.0)
        wing = next(p for p in models["quail"]["parts"] if p["name"] == "wing_r")
        self.assertEqual(models["quail"]["bones"]["wing_r"]["pivot"][0], wing["from"][0])

    def test_dark_ears(self):
        shape = {"plan": "quadruped", **SAMPLES["quadruped"], "ears": "round"}
        plain, dark = (build(dict(shape, extras=e))[-1] for e in ([], ["dark_ears"]))
        self.assertNotEqual(plain, dark)

    def test_extra_tails_lay_out_boxes(self):
        for tail in ("none", "short", "long", "bushy", "ringed", "flat"):
            well_formed(self, build({"plan": "quadruped", **SAMPLES["quadruped"], "tail": tail})[-1])

    def test_every_record_builds_and_matches_its_height(self):
        for record in records():
            with self.subTest(record["key"]):
                parts = build(record["shape"])[-1]
                well_formed(self, parts)
                tiles(record)
                top = max(p["to"][1] for p in parts) * 25  # one unit is 25 mm
                self.assertAlmostEqual(top / record["height_mm"], 1, delta=0.25)

    def test_drops_are_known_items(self):
        known = (ROOT / "crates/mw-content/tests/known_items.txt").read_text(encoding="utf-8").split()
        names = {line.removeprefix("base:") for line in known}
        for record in records():
            self.assertLessEqual(set(record["drops"]), names, record["key"])

    def test_palette_is_hex(self):
        for name, colour in PALETTE.items():
            self.assertRegex(colour, "^#[0-9a-f]{6}$", name)


if __name__ == "__main__":
    unittest.main()
