"""直接核对默认包里的设备造型与贴图，无需加载制图工具或图形设备。"""

import json
import unittest

from project_files import ROOT


class PackagedRigTextures(unittest.TestCase):
    def test_all_faces_have_a_base_tile(self):
        pack = ROOT / "assets/packs/default"
        models = sorted((pack / "models/rigs").glob("*.json"))
        self.assertTrue(models, "缺少设备造型")
        available = {p.stem for p in (pack / "textures/block").glob("*.png")}
        missing = set()
        for path in models:
            for name, rig in json.loads(path.read_text(encoding="utf-8")).items():
                for group in rig["groups"]:
                    for solid in group["solids"]:
                        for tile in solid["tex"].values():
                            if tile not in available:
                                missing.add(f"{path.name} / {name} / {tile}")
        self.assertFalse(missing, "缺少方块贴图：" + "、".join(sorted(missing)))
