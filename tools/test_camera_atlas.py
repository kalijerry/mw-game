"""提交的监控图集须与默认材质包一致。"""
import unittest

from PIL import Image, ImageChops

import build_camera_atlas as atlas


class CameraAtlasTest(unittest.TestCase):
    def test_committed_atlas_matches_the_pack(self):
        image, data = atlas.build()
        hint = "请运行 python3 -B tools/build_camera_atlas.py"
        self.assertEqual(atlas.OUT_JSON.read_text(encoding="utf-8"), atlas.encode(data), hint)
        committed = Image.open(atlas.OUT_PNG).convert("RGBA")
        self.assertEqual(committed.size, image.size, hint)
        self.assertIsNone(ImageChops.difference(committed, image).getbbox(alpha_only=False), hint)


if __name__ == "__main__":
    unittest.main()
