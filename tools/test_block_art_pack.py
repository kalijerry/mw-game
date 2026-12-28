"""方块导出成工程文件再读回来，方块表一项不变、没有贴图被当成画过；画过的能认出来。要 Pillow。"""
import base64
import io
import json
import tempfile
import unittest
from pathlib import Path

try:
    from PIL import Image
except ImportError as error:
    raise unittest.SkipTest("Pillow is not installed") from error

import block_art
from block_model import PACK, build
from pack_tables import read_blocks


def put(folder, name, model, note):
    (Path(folder) / f"{name}.bbmodel").write_text(json.dumps(model), "utf-8")
    (Path(folder) / f"{name}.json").write_text(json.dumps(note), "utf-8")


class BlockArtTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.blocks = read_blocks(PACK)

    def test_every_block_survives_the_round_trip(self):
        for key, look in self.blocks.items():
            with self.subTest(block=key):
                model, note = build(key, look)
                self.assertEqual(block_art.entry(look, model, note), look)

    def test_painted_leaves_keep_their_width(self):
        model, note = build("base:leaves", self.blocks["base:leaves"])
        with tempfile.TemporaryDirectory() as folder:
            image = block_art.picture(model["textures"][0])
            image.putpixel((0, 0), (1, 2, 3, 255))
            data = io.BytesIO()
            image.save(data, "PNG")
            model["textures"][0]["source"] = "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()
            put(folder, "leaves", model, note)
            self.assertEqual(block_art.tiles(16, Path(folder))["leaves"].size, (16, 16))

    def test_each_size_keeps_its_own_drawing(self):
        model, note = build("base:planks", self.blocks["base:planks"])
        names = [block_art.stem(t) for t in model["textures"]]
        self.assertIn("planks@32", names)
        with tempfile.TemporaryDirectory() as folder:
            paint = lambda name, colour: self.paint(model["textures"][names.index(name)], colour)
            paint("planks", (1, 2, 3, 255))
            put(folder, "planks", model, note)
            self.assertEqual(block_art.tiles(32, Path(folder))["planks"].getpixel((0, 0)), (1, 2, 3, 255))  # 没单独画的跟着 16 走
            paint("planks@32", (4, 5, 6, 255))
            put(folder, "planks", model, note)
            self.assertEqual(block_art.tiles(32, Path(folder))["planks"].getpixel((0, 0)), (4, 5, 6, 255))
            self.assertEqual(block_art.tiles(16, Path(folder))["planks"].getpixel((0, 0)), (1, 2, 3, 255))

    @staticmethod
    def paint(texture, colour):
        image = block_art.picture(texture)
        image.putpixel((0, 0), colour)
        data = io.BytesIO()
        image.save(data, "PNG")
        texture["source"] = "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()

    def test_painted_textures_and_moved_boxes_come_back(self):
        key = next(k for k, v in self.blocks.items() if "boxes" in v.get("parts", {}))
        model, note = build(key, self.blocks[key])
        with tempfile.TemporaryDirectory() as folder:
            put(folder, "toy", model, note)
            self.assertEqual(block_art.painted(Path(folder)), {})
            image = block_art.picture(model["textures"][0])
            image.putpixel((0, 0), (1, 2, 3, 255))
            data = io.BytesIO()
            image.save(data, "PNG")
            model["textures"][0]["source"] = "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()
            model["elements"][0]["to"][1] = 7.5
            put(folder, "toy", model, note)
            name = block_art.stem(model["textures"][0])
            self.assertEqual(list(block_art.painted(Path(folder))), [name])
            self.assertEqual(block_art.tiles(64, Path(folder))[name].getpixel((0, 0)), (1, 2, 3, 255))
            self.assertEqual(block_art.table(self.blocks, Path(folder))[key]["parts"]["boxes"][0]["to"][1], 7.5)


if __name__ == "__main__":
    unittest.main()
