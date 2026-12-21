"""监控图集自身要完整。材质包改动后图集可以晚一步重新生成（网页上缺的方块画成灰格），
所以这里不要求它与材质包逐像素一致，免得改贴图的提交被它拦下。"""
import json
import unittest

from PIL import Image

import build_camera_atlas as atlas


class CameraAtlasTest(unittest.TestCase):
    def test_index_points_inside_the_committed_image(self):
        data = json.loads(atlas.OUT_JSON.read_text(encoding="utf-8"))
        size = (data["columns"] * data["tile"], data["rows"] * data["tile"])
        self.assertEqual(Image.open(atlas.OUT_PNG).size, size)
        slots = data["columns"] * data["rows"]
        self.assertTrue(all(0 <= t < slots for pair in data["blocks"].values() for t in pair))

    def test_the_tool_still_reads_the_default_pack(self):
        image, data = atlas.build()
        self.assertGreater(len(data["blocks"]), 100)
        self.assertEqual(image.width, data["columns"] * data["tile"])


if __name__ == "__main__":
    unittest.main()
