"""Rules of the machine looks: every block has its own look and the tile budget holds."""
import hashlib
import json
import re
import unittest
from pathlib import Path

from pack_glyphs import SIGNS
from pack_palette import RAMPS
from pack_tech_blocks import PENDING, RULES, SHELL_FRONTS, SHELLS, look_of, tech_entries
from pack_tech_looks import FORMS, PLATES

PACK = Path(__file__).resolve().parent.parent / "assets/packs/default"
# The renderer holds 2048 distinct tiles; the rest is left for item icons and other packs.
TILE_BUDGET = 1850


class TechLooks(unittest.TestCase):
    def test_no_placeable_block_borrows_another_machines_shell(self):
        blocks = json.loads((PACK / "blocks.json").read_text(encoding="utf-8"))["blocks"]
        borrowed = [k for k, v in blocks.items() if v.get("faces", {}).get("front") in SHELL_FRONTS
                    and k.split(":")[1] not in SHELLS and not PENDING.match(k.split(":")[1])]
        self.assertEqual(borrowed, [])

    def test_a_block_without_a_rule_is_an_error_naming_it(self):
        shell = {"model": "faces", "faces": {"front": "assembler_front"}}
        with self.assertRaisesRegex(ValueError, "never_heard_of_it"):
            tech_entries({"never_heard_of_it": shell})

    def test_rules_name_existing_parts(self):
        for pattern, material, form, sign, color in RULES:
            self.assertIn(material, {"pearl", "timber", *PLATES}, pattern)
            self.assertIn(form, FORMS, pattern)
            self.assertIn(sign, SIGNS, pattern)
            self.assertIn(color, RAMPS, pattern)

    def test_tiers_differ_and_keep_the_sign(self):
        low, high = look_of("assembler_t2"), look_of("assembler_t5")
        self.assertEqual(low[:4], high[:4])
        self.assertEqual((low[4], high[4]), (2, 5))

    def test_signs_fit_the_window(self):
        for name, text in SIGNS.items():
            rows = [r for r in text.split("/") if r]
            self.assertLessEqual(len(rows), 8, name)
            self.assertLessEqual(max(map(len, rows)), 10, name)
            self.assertIsNone(re.search(r"[^#o+.]", "".join(rows)), name)

    def test_distinct_tiles_stay_within_the_budget(self):
        tiles = {hashlib.sha256(p.read_bytes()).digest() for p in (PACK / "textures").rglob("*.png")}
        self.assertLess(len(tiles), TILE_BUDGET)


if __name__ == "__main__":
    unittest.main()
