"""完整版内容总表和体量统计的测试。"""

import copy
import json
from pathlib import Path
import tempfile
import unittest

import volume_stats as stats
import volume_table as table


class TableTest(unittest.TestCase):
    def test_table_is_fresh_and_large_enough(self):
        self.assertEqual(table.main(["--check"]), 0)

    def test_room_never_falls_below_sound(self):
        row = {"blocks": [{"room": {"fits": 5}}, {"room": None}], "sound": 8}
        self.assertEqual(table.room(row), 8)
        self.assertEqual(table.room({**row, "sound": 2}), 5)

    def test_bad_rows_are_named(self):
        row = copy.deepcopy(table.load()[0])
        self.assertEqual(table.inspect(row), [])
        row["blocks"][0]["state"] = "差不多"
        row["blocks"][1]["issue"] = None
        row["blocks"][2]["quests"].pop("plant")
        self.assertEqual(len(table.inspect(row)), 3)

    def test_hours_follow_quest_kinds(self):
        block = {"quests": {"step": 3, "process": 4, "line": 1, "plant": 1}}
        self.assertEqual(table.quests(block), 9)
        self.assertEqual(table.hours(block), 1 + 5 + 4 + 10)

    def test_a_stale_table_does_not_fail_the_check(self):
        before = table.TABLE
        with tempfile.TemporaryDirectory() as root:
            table.TABLE = Path(root) / "table.md"
            table.TABLE.write_text("旧总表", encoding="utf-8")
            try:
                self.assertEqual(table.main(["--check"]), 0)
                self.assertEqual(table.TABLE.read_text(encoding="utf-8"), "旧总表")
            finally:
                table.TABLE = before

    def test_fits_file_names_real_blocks(self):
        blocks = [b for row in table.load() for b in row["blocks"]]
        room = json.loads(table.FITS.read_text(encoding="utf-8"))
        self.assertEqual(set(room) - {b["name"] for b in blocks}, set())
        self.assertTrue(all(r["basis"] in table.BASES and r["fits"] >= 0 for r in room.values()))

    def test_blocks_without_a_fit_are_left_out_of_the_sum(self):
        blocks = [{"room": {"fits": 7}}, {"room": None}]
        self.assertEqual(table.fits(blocks), 7)

    def test_written_quests_are_counted_by_file_name(self):
        with tempfile.TemporaryDirectory() as root:
            pack = Path(root) / "machine"
            pack.mkdir()
            debt = Path(root) / "debt.txt"
            debt.write_text("# 说明\nal:sheet\nal:late\n", encoding="utf-8")
            quests = [("al:ingot", "al:first"), ("al:sheet", "al:first"), ("al:wire", "al:late")]
            text = json.dumps({"quests": [{"id": i, "chapter": c} for i, c in quests]})
            (pack / "05-electric-aluminum.json").write_text(text, encoding="utf-8")
            (pack / "06-info.json").write_text(text, encoding="utf-8")
            self.assertEqual(table.written("05-electric", Path(root), debt), (3, 1))


class StatsTest(unittest.TestCase):
    TEXT = "\n".join(
        [
            "item\tiron_ore\t铁矿\tMaterial",
            "item\tiron_ingot\t铁锭\tMaterial",
            "item\tcopper_plate\t铜板\tMaterial",
            "item\tiron_plate\t铁板\tMaterial",
            "item\tpress_t3\t冲压机\tDevice",
            "item\tghost\t拿不到\tMaterial",
            "source\tiron_ore\tWorld\t",
            "step\tfurnace\tiron_ore\t\tiron_ingot\t",
            "step\tworkbench\tiron_ingot\t\tpress_t3\t",
            "step\tpress_t3\tiron_ingot\t\tiron_plate\t",
            "step\tpress_t3\tiron_ingot\t\tcopper_plate\t",
            "step\tpress_t3\tghost\t\tghost\t",
        ]
    )

    def test_reachability_and_eras(self):
        text = self.TEXT.replace("step\tfurnace", "step\thand")
        data = stats.read(text)
        have, _ = stats.eras(*data)
        self.assertEqual(have["iron_ingot"], 2)
        self.assertEqual(have["iron_plate"], 3)
        self.assertEqual([row[0] for row in stats.missing(*data)], ["ghost"])

    def test_material_swaps_count_once(self):
        data = stats.read(self.TEXT.replace("step\tfurnace", "step\thand"))
        steam = stats.summary(*data)[3]
        self.assertEqual(steam, [3, 3, 2])

    def test_numbers_past_the_last_era_stay_in_it(self):
        lines = ["item\tlog\t木\tBlock", "item\tlayer_t8\t层\tDevice", "source\tlog\tWorld\t"]
        rows = stats.summary(*stats.read("\n".join(lines + ["step\thand\tlog\t\tlayer_t8\t"])))
        self.assertEqual(rows[7], [1, 1, 1])

    def test_missing_station_blocks_the_chain(self):
        have, _ = stats.eras(*stats.read(self.TEXT))
        self.assertNotIn("iron_ingot", have)

    def test_unlisted_source_is_reported(self):
        lines = [f"item\tpart_{i}\t件\tMaterial" for i in range(6)] + ["item\tore_new\t新矿\tMaterial"]
        lines += [f"step\thand\tore_new\t\tpart_{i}\t" for i in range(6)]
        data = stats.read("\n".join(lines))
        self.assertEqual(stats.blockers(*data), [("ore_new", 6)])
        fixed = stats.read("\n".join(lines + ["source\tore_new\tWorld\t"]))
        self.assertEqual(stats.blockers(*fixed), [])

    def test_a_station_nobody_registered_is_reported(self):
        lines = ["item\tkiln_t2\t窑\tDevice", "step\tkiln_t2\t\t\t\t", "step\tkiln\t\t\t\t", "step\thand\t\t\t\t"]
        items, steps, _ = stats.read("\n".join(lines))
        self.assertEqual(stats.unknown_stations(items, steps), ["kiln"])


if __name__ == "__main__":
    unittest.main()
