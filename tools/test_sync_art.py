"""同步脚本要覆盖手持器具和每一份建筑原件；没改过的造型原件不改变成品。"""
import json
import tempfile
import unittest
from pathlib import Path

import rig_art
import sync_art
import sync_art_delta
from rig_model_export import embed


class SyncArtTest(unittest.TestCase):
    def test_every_building_is_imported_and_scripts_exist(self):
        commands = list(sync_art.commands(sync_art.ROOT))
        for script, *_ in commands:
            self.assertTrue((sync_art.ROOT / script).is_file(), script)
        imported = {c[2] for c in commands if c[0].endswith("blueprint_model.py")}
        buildings = {str(p) for p in (sync_art.ROOT / "art" / "buildings").glob("*.bbmodel")}
        self.assertEqual(imported, buildings)

    def scripts(self, *changed):
        return [c[0].removeprefix("tools/") for c in sync_art.commands(sync_art.ROOT, set(changed))]

    def test_only_affected_steps_run(self):
        self.assertEqual(self.scripts(), [])
        self.assertEqual(self.scripts("art/README.md", "crates/x/data.json", "tools/test_rigs.py", sync_art.MARK), [])
        self.assertEqual(self.scripts("art/items/bow.bbmodel"), ["held_model.py"])
        self.assertEqual(self.scripts("art/blocks/a.json"), list(sync_art.PACKS))
        self.assertEqual(self.scripts("art/machines/a.bbmodel"), ["gen_bodies.py", *sync_art.PACKS])
        self.assertEqual(self.scripts("art/buildings/steel.bbmodel"), ["blueprint_model.py"])

    def test_new_art_kind_runs_everything_and_scripts_alone_run_nothing(self):
        every = [c[0].removeprefix("tools/") for c in sync_art.commands(sync_art.ROOT)]
        self.assertEqual(self.scripts("art/new_kind/a.bbmodel"), every)
        self.assertEqual(self.scripts("tools/pack_palette.py"), [])

    def test_only_art_caused_differences_are_applied(self):
        resolve = sync_art_delta.resolve
        self.assertEqual(resolve("a.json", b"hand\n", b"hand\n", None), (None, False))
        self.assertEqual(resolve("a.json", b"hand edited\n", b"made\n", None), (b"hand edited\n", True))
        ours, base, theirs = b"a\nx\ny\nz\nhand\n", b"a\nx\ny\nz\n", b"art\nx\ny\nz\n"
        self.assertEqual(resolve("t.json", ours, base, theirs), (b"art\nx\ny\nz\nhand\n", False))
        self.assertEqual(resolve("t.png", b"other", b"old", b"new"), (b"new", False))

    def test_converted_but_untouched_rig_keeps_the_script_shape(self):
        shape = {"size": [1, 1, 1], "groups": [{"solids": [{"box": [0.0, 0.0, 0.0, 16.0, 8.0, 16.0],
                                                           "tex": {"all": "rig_steel", "up": "rig_steel"}}]}]}
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "probe.bbmodel"
            model = embed("probe", shape, {})
            path.write_text(json.dumps(model), "utf-8")
            self.assertIs(rig_art.load(path, shape)["groups"], shape["groups"])
            model["elements"][0]["to"][1] += 1
            path.write_text(json.dumps(model), "utf-8")
            self.assertNotEqual(rig_art.load(path, shape)["groups"], shape["groups"])


if __name__ == "__main__":
    unittest.main()
