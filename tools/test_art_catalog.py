"""美术总目录：小图画得出、下载文件齐全、清单跟着条目走。要 Pillow 和 numpy。"""
import base64
import io
import json
import tempfile
import unittest
import zipfile
from pathlib import Path

try:
    import numpy  # noqa: F401
    from PIL import Image
except ImportError as error:
    raise unittest.SkipTest("Pillow or numpy is not installed") from error

from art_catalog import build
from art_preview import render


def cube():
    data = io.BytesIO()
    Image.new("RGBA", (16, 16), (200, 40, 40, 255)).save(data, "PNG")
    faces = {f: {"uv": [0, 0, 16, 16], "texture": 0} for f in ("north", "south", "east", "west", "up", "down")}
    return {"elements": [{"uuid": "a", "type": "cube", "from": [0, 0, 0], "to": [16, 16, 16], "faces": faces}],
            "textures": [{"name": "red.png", "source": "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()}]}


class CatalogTest(unittest.TestCase):
    def test_a_cube_is_drawn_with_its_texture(self):
        image = render(cube(), 64)
        red, green, _, alpha = image.getpixel((32, 32))
        self.assertEqual(alpha, 255)
        self.assertGreater(red, green * 2)
        self.assertEqual(image.getpixel((0, 0))[3], 0)

    def test_every_entry_gets_a_file_a_picture_and_a_row(self):
        text = json.dumps(cube())
        entries = [("blocks", "toy", "玩具", text, '{"block":"toy"}', False), ("machines", "rig", "机器", text, None, True)]
        with tempfile.TemporaryDirectory() as folder:
            items = build(folder, entries, workers=1)
            self.assertEqual([i["id"] for i in items], ["rig", "toy"])  # 机器排在方块前
            for item in items:
                self.assertTrue((Path(folder) / item["file"]).exists())
                self.assertTrue((Path(folder) / item["thumb"]).exists())
            with zipfile.ZipFile(Path(folder) / "files/blocks/toy.zip") as pack:
                self.assertEqual(sorted(pack.namelist()), ["toy.bbmodel", "toy.json"])
            self.assertIn("玩具", (Path(folder) / "data.js").read_text("utf-8"))


if __name__ == "__main__":
    unittest.main()
