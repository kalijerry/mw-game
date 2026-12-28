"""长方体清单和工程文件互转：每份现有清单往返后逐格相同；`art/buildings/` 里的稿子和清单一致。"""
import json
import tempfile
import unittest
from pathlib import Path

import blueprint_cells
import blueprint_model as tool
from box_list import save

LARGEST = 200_000  # 字节；更大的清单只在改它时手工核，全量往返太慢


def lists():
    return [p for d in tool.LISTS for p in sorted((tool.ROOT / d).glob("*.txt"))]


class BlueprintModel(unittest.TestCase):
    def test_every_list_survives_the_round_trip(self):
        for path in lists():
            if path.stat().st_size > LARGEST:
                continue
            with self.subTest(path.name):
                head, groups, tail = blueprint_cells.parse(path.read_text("utf-8"))
                back = tool.groups_of(tool.model(path.stem, groups))
                self.assertTrue(blueprint_cells.same(groups, back))
                again = blueprint_cells.parse(blueprint_cells.write(head, groups, tail))
                self.assertTrue(blueprint_cells.same(groups, again[1]))
                self.assertEqual((head, tail), (again[0], again[2]))

    def test_checked_in_models_match_their_lists(self):
        for path in sorted(tool.ART.glob("*.bbmodel")):
            with self.subTest(path.name):
                text = tool.find(path.stem).read_text("utf-8")
                self.assertEqual(text, tool.merged(text, tool.load(path)),
                                 "清单和工程文件不一致：跑 python3 -B tools/blueprint_model.py import")

    def test_edits_come_back_and_bad_shapes_are_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            listing = Path(folder) / "shed.txt"
            listing.write_text("# 棚\nview a 1\n> shell\n= brick\n0 0 0 1 0 0\n+ 1 2 3\n", "utf-8")
            path = tool.export(str(listing), Path(folder))
            data = json.loads(path.read_text("utf-8"))
            data["elements"][0]["to"][1] = 32  # 加高一层
            path.write_text(json.dumps(data), "utf-8")
            tool.bring_back(path, listing)
            self.assertEqual(listing.read_text("utf-8"), "# 棚\nview a 1\n> shell\n= brick\n0 0 0 1 1 0\n+ 1 2 3\n")
            for broken in ({"to": [8, 16, 16]}, {"rotation": [0, 45, 0]}, {"type": "mesh"}):
                changed = json.loads(json.dumps(data))
                changed["elements"][0].update(broken)
                with self.assertRaises(tool.ModelError):
                    tool.groups_of(changed)
            twice = json.loads(json.dumps(data))
            twice["elements"].append({**data["elements"][0], "uuid": "again"})
            twice["outliner"][0]["children"].append("again")  # 同一组里叠住
            with self.assertRaises(tool.ModelError):
                tool.groups_of(twice)

    def test_save_leaves_lists_without_a_model_alone(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "no_model_of_this_name.txt"
            save(path, "= a\n0 0 0 0 0 0\n")
            self.assertEqual(path.read_text("utf-8"), "= a\n0 0 0 0 0 0\n")


if __name__ == "__main__":
    unittest.main()
