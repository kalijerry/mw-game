"""平面贴图原件：导出再盖回去逐像素不变，画过的进游戏，细尺寸跟着走。"""
import base64
import io
import json
import shutil
import tempfile
import unittest
from pathlib import Path

try:
    from PIL import Image

    import texture_art
    import texture_model
except ImportError as missing:  # some jobs collect the tests without Pillow
    raise unittest.SkipTest(f"needs Pillow: {missing}") from missing

RED = (255, 0, 0, 255)


def paint(path):
    """像软件另存那样：换掉工程文件里内嵌的图。"""
    model = json.loads(path.read_text("utf-8"))
    image = texture_art.read(path)
    image.putpixel((0, 0), RED)
    data = io.BytesIO()
    image.save(data, "PNG")
    model["textures"][0]["source"] = texture_art.PNG_URL + base64.b64encode(data.getvalue()).decode()
    path.write_text(json.dumps(model), "utf-8")


class TextureArt(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.art = self.tmp / "art"

    def copy(self, pack):
        dest = self.tmp / "out" / pack
        shutil.copytree(texture_model.PACKS / pack, dest, ignore=shutil.ignore_patterns("sounds", "sizes"))
        return dest

    def export(self, *selectors, png=False):
        return texture_model.export(selectors, png, self.art)

    def test_every_default_texture_comes_back_unchanged(self):
        written, kept, elsewhere = self.export("default")
        self.assertGreater(written, 3000)
        self.assertGreater(elsewhere, 0)
        self.assertEqual(texture_art.overlay(self.copy("default"), folder=self.art), set())
        self.assertEqual(self.export("default"), (0, written + kept, elsewhere))
        errors, _, count = texture_model.check(self.art)
        self.assertEqual((errors, count), ([], written))

    def test_other_packs_and_finer_sizes_export(self):
        self.export("modern/item/*", "default/gui", png=True)
        self.export("default/sizes/32/item/*_ingot", "default/colormaps", "default/font")
        self.assertEqual(texture_art.overlay(self.copy("modern"), "modern", folder=self.art), set())
        out = self.copy("default")
        self.assertEqual(texture_art.overlay(out, folder=self.art), set())
        self.assertEqual(texture_art.overlay(out, size=32, folder=self.art) - set(texture_art.sources("default", self.art)),
                         {k.removeprefix("sizes/32/") for k in texture_art.sources("default", self.art) if k.startswith("sizes/")})

    def test_a_painted_texture_wins_and_finer_sizes_follow(self):
        self.export("default/item/iron_ingot")
        paint(self.art / "default/item/iron_ingot.bbmodel")
        out = self.copy("default")
        changed = texture_art.overlay(out, folder=self.art)
        self.assertEqual(changed, {"item/iron_ingot"})
        texture_art.overlay(out / "sizes32", size=32, changed=changed, folder=self.art)
        with Image.open(out / "sizes32/textures/item/iron_ingot.png") as image:
            self.assertEqual((image.size, image.getpixel((1, 1))), ((32, 32), RED))
        own = self.art / "default/sizes/32/item/iron_ingot.png"
        own.parent.mkdir(parents=True)
        Image.new("RGBA", (32, 32), (0, 0, 255, 255)).save(own)
        texture_art.overlay(out / "sizes32", size=32, changed=changed, folder=self.art)
        self.assertEqual(texture_art.read(out / "sizes32/textures/item/iron_ingot.png").getpixel((1, 1)), (0, 0, 255, 255))

    def test_only_unreadable_or_misplaced_files_fail(self):
        item = self.art / "default/item"
        item.mkdir(parents=True)
        Image.new("RGB", (16, 16), "blue").save(item / "iron_ingot.png")  # 画图软件常存成无透明通道
        Image.new("RGBA", (16, 16)).save(item / "a_new_icon.png")
        errors, notes, _ = texture_model.check(self.art)
        self.assertEqual((errors, len(notes)), ([], 1))
        (item / "a_new_icon.bbmodel").write_text("{}", "utf-8")
        self.assertIn("只留一个", texture_model.check(self.art)[0][0])
        (item / "a_new_icon.bbmodel").unlink()
        (item / "apple.png").write_bytes(b"not a picture")
        Image.new("RGBA", (16, 16)).save(self.art / "default/loose.png")
        errors = "\n".join(texture_model.check(self.art)[0])
        self.assertIn("读不了", errors)
        self.assertIn("放错目录", errors)


if __name__ == "__main__":
    unittest.main()
