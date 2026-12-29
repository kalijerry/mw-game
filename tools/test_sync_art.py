"""同步脚本要覆盖手持器具和每一份建筑原件。"""
import unittest

import sync_art


class SyncArtTest(unittest.TestCase):
    def test_every_building_is_imported_and_scripts_exist(self):
        commands = list(sync_art.commands(sync_art.ROOT))
        for script, *_ in commands:
            self.assertTrue((sync_art.ROOT / script).is_file(), script)
        imported = {c[2] for c in commands if c[0].endswith("blueprint_model.py")}
        buildings = {str(p) for p in (sync_art.ROOT / "art" / "buildings").glob("*.bbmodel")}
        self.assertEqual(imported, buildings)


if __name__ == "__main__":
    unittest.main()
