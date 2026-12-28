"""五档贴图覆盖、材质图原值、旧层回退与平面原件回读。"""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

try:
    from PIL import Image

    import texture_art as art
    import texture_model as model
    import texture_tiers
    from check_pack import check_pack
except ImportError as missing:
    raise unittest.SkipTest(f"needs Pillow: {missing}") from missing


def picture(path, size, rgba):
    path.parent.mkdir(parents=True, exist_ok=True)
    image = Image.new("RGBA", (size, size), rgba)
    image.save(path)
    return image


def maps(path, size, gloss=181):
    image = picture(path, size, (gloss, 255, 77, 1))
    image.putpixel((1, 0), (7, 0, 234, 189))
    image.save(path)
    return image


class Tiers(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.art = Path(tmp.name) / "art"
        self.packs = Path(tmp.name) / "packs"
        for name, side in (("default", 16), ("modern", 256), ("relief", 256)):
            pack = self.packs / name
            pack.mkdir(parents=True)
            manifest = dict(format_version=1, name=name, id=name, version="1", tile_size=side)
            (pack / "pack.json").write_text(json.dumps(manifest), "utf-8")

    def generate(self, pack):
        out = self.packs / pack
        changed = art.overlay(out, pack, folder=self.art)
        if pack == "default":
            for size in (32, 64):
                art.overlay(out / "sizes" / str(size), size=size, changed=changed, folder=self.art)
        return out

    def test_two_packs_five_independent_drawings_and_exact_maps(self):
        for index, name in enumerate(("default", "modern")):
            expected = {}
            for n, side in enumerate((16, 32, 64, 128, 256)):
                folder = "" if name == "default" and side == 16 else f"sizes/{side}"
                src = self.art / name / folder
                target = self.packs / name / folder / "textures"
                for kind in ("block", "item"):
                    key = f"{kind}/test_tile.png"
                    expected[target / key] = picture(src / key, side, (50 + n, 200 - index, 10, 255))
                key = "block/test_tile_m.png"
                expected[target / key] = maps(src / key, side, 100 * index + 10 * n)
            out = self.generate(name)
            self.assertEqual(check_pack(out), [])
            for path, want in expected.items():
                self.assertTrue(art.same(path, want), path)
            self.assertEqual(len(list(model.tiers(f"{name}/block/test_tile", self.art, self.packs))), 10)
        self.assertEqual(model.check(self.art, self.packs)[0], [])

    def test_sized_modern_does_not_replace_root_or_keep_an_old_map(self):
        root = self.packs / "modern/textures/block"
        original = picture(root / "steel.png", 32, (3, 8, 2, 255))
        surface = maps(root / "steel_m.png", 32)
        source = self.art / "modern/sizes/64/block"
        color = picture(source / "steel.png", 64, (31, 48, 90, 255))
        maps(source / "steel_m.png", 64)
        out = self.generate("modern")
        tier = out / "sizes/64/textures/block"
        self.assertTrue(art.same(tier / "steel.png", color))
        self.assertFalse((out / "sizes/16").exists())
        (source / "steel_m.png").unlink()
        self.generate("modern")
        self.assertFalse((tier / "steel_m.png").exists())
        self.assertTrue(art.same(root / "steel_m.png", surface))
        (source / "steel.png").unlink()
        self.generate("modern")
        self.assertFalse((tier / "steel.png").exists())
        self.assertTrue(art.same(root / "steel.png", original))
        picture(self.art / "modern/block/steel.png", 256, (44, 0, 89, 255))
        self.generate("modern")
        self.assertFalse((root / "steel_m.png").exists())

    def test_default_uses_fresh_base_channels_but_never_for_a_different_drawing(self):
        src = self.art / "default"
        picture(src / "block/steel.png", 16, (2, 2, 2, 255))
        maps(src / "block/steel_m.png", 16)
        own = picture(src / "sizes/32/block/steel.png", 32, (33, 2, 2, 255))
        out = self.generate("default")
        self.assertTrue(art.same(out / "sizes/32/textures/block/steel.png", own))
        self.assertFalse((out / "sizes/32/textures/block/steel_m.png").exists())
        larger = art.read(out / "sizes/64/textures/block/steel_m.png")
        self.assertEqual(larger.getpixel((3, 0)), (181, 255, 77, 1))
        self.assertEqual(larger.getpixel((4, 0)), (7, 0, 234, 189))
        self.assertFalse((out / "sizes/128").exists())

    def test_invalid_dimensions_and_missing_pairs(self):
        block = self.art / "modern/sizes/128/block"
        picture(block / "tin.png", 128, (0, 0, 0, 255))
        for side, data, reason in ((64, (44, 255, 1, 255), "128"),
                                   (128, (99, 17, 1, 255), "metal"),
                                   (128, (99, 0, 1, 0), "height")):
            picture(block / "tin_m.png", side, data)
            self.assertIn(reason, str(model.check(self.art, self.packs)[0]))
            with self.assertRaises(art.TextureError):
                self.generate("modern")
        maps(block / "tin_m.png", 128)
        (block / "tin.png").unlink()
        self.assertIn("缺少颜色图", str(model.check(self.art, self.packs)[0]))
        picture(block.parent / "gui/button.png", 128, (1, 1, 1, 1))
        picture(self.art / "modern/sizes/96/item/new.png", 96, (2, 1, 1, 1))
        self.assertEqual(str(model.check(self.art, self.packs)[0]).count("放错目录"), 2)

    def test_larger_sheets_and_animation_strips_keep_their_shape(self):
        self.assertEqual(list(texture_tiers.errors("gui/button", Image.new("RGBA", (24, 24)), 16)), [])
        for key, expected in (("block/water", (128, 512)), ("block/tall_sward", (256, 256))):
            self.assertEqual(texture_tiers.extent(key, 128), expected)
        layer = self.packs / "modern/sizes/64/textures"
        picture(layer / "item/gear.png", 32, (1, 2, 3, 4))
        maps(layer / "block/stone_m.png", 64)
        problems = str(check_pack(self.packs / "modern"))
        self.assertIn("gear", problems)
        self.assertIn("stone.png", problems)

    def test_shipped_pixels_survive_the_project_roundtrip(self):
        for key in ("item/iron_ingot", "gui/button"):
            original = art.ART / "default" / (key + ".bbmodel")
            self.assertTrue(art.same(model.PACKS / "default" / art.packed(key), art.read(original)), key)
        for key in ("default/item/iron_ingot", "modern/block/stone", "modern/block/stone_m", "relief/block/stone"):
            path = self.art / (key + ".bbmodel")
            pack, tile = key.split("/", 1)
            source = model.PACKS / pack / art.packed(tile)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(model.project(path.stem, source)), "utf-8")
            self.assertTrue(art.same(source, art.read(path)), key)

    def test_export_a_surface_even_when_the_block_owns_the_color(self):
        pack = self.packs / "default"
        data = {"blocks": {"stone": {"faces": {"all": "stone"}}}}
        (pack / "blocks.json").write_text(json.dumps(data), "utf-8")
        picture(pack / "textures/block/stone.png", 16, (40, 54, 63, 255))
        want = maps(pack / "textures/block/stone_m.png", 16)
        self.assertEqual(model.export(["default"], folder=self.art, packs=self.packs), (0, 0, 2))
        self.assertEqual(model.export(["default/block/stone_m"], folder=self.art, packs=self.packs), (1, 0, 0))
        self.assertFalse((self.art / "default/block/stone.bbmodel").exists())
        surface = self.art / "default/block/stone_m.bbmodel"
        self.assertEqual(art.read(surface).tobytes(), want.tobytes())
        self.assertEqual(art.overlay(pack, folder=self.art), set())

    def test_export_an_explicit_tier_as_a_project(self):
        (self.packs / "default/blocks.json").write_text('{"blocks":{}}', "utf-8")
        path = self.packs / "modern/sizes/16/textures/block/stone.png"
        expected = picture(path, 16, (11, 23, 79, 255))
        picture(self.packs / "modern/textures/block/stone.png", 256, (2, 7, 8, 255))
        self.assertEqual(model.export(["modern"], folder=self.art, packs=self.packs), (1, 0, 0))
        self.assertFalse((self.art / "modern/sizes").exists())
        self.assertEqual(model.export(["modern/sizes/16"], folder=self.art, packs=self.packs), (1, 0, 0))
        self.assertEqual(model.export(["modern/sizes/16"], folder=self.art, packs=self.packs), (0, 1, 0))
        self.assertEqual(art.read(self.art / "modern/sizes/16/block/stone.bbmodel").tobytes(), expected.tobytes())


    def test_modern_writer_and_optional_archive(self):
        try:
            import gen_modern_pack as modern
        except ImportError as missing:
            self.skipTest(str(missing))
        pixels = self.packs / "default/sizes/32/textures"
        picture(pixels / "block/stone.png", 32, (38, 99, 112, 255))
        maps(pixels / "block/stone_m.png", 32)
        picture(pixels / "item/hammer.png", 32, (71, 48, 90, 255))
        want = picture(self.art / "modern/sizes/128/block/stone.png", 128, (172, 42, 7, 255))
        surface = maps(self.art / "modern/sizes/128/block/stone_m.png", 128)
        root = self.packs.parent
        archive = self.packs / "relief"
        old = (archive / "pack.json").read_bytes()
        with patch.object(modern, "PIXELS", pixels), patch.object(art, "ART", self.art), patch.object(modern, "Pool") as pool:
            # 少量输入在当前进程串行画，仍经过正式的生成、覆盖和写包路径。
            pool.return_value.__enter__.return_value.map.side_effect = lambda fn, jobs, **kw: list(map(fn, jobs))
            with patch.object(modern, "ROOT", root):
                modern.main([])
            output = root / "assets/packs/modern"
            self.assertFalse((root / "assets/packs/relief").exists())
            self.assertEqual(check_pack(output), [])
            self.assertTrue(art.same(output / "sizes/128/textures/block/stone.png", want))
            self.assertTrue(art.same(output / "sizes/128/textures/block/stone_m.png", surface))
            self.assertEqual(art.read(output / "textures/block/stone.png").size, (256, 256))
            self.assertFalse((output / "sizes/64").exists())
            self.assertEqual((archive / "pack.json").read_bytes(), old)
            modern.main([output, archive])
            self.assertTrue((archive / "textures/block/stone.png").is_file())
            self.assertEqual(check_pack(archive), [])


if __name__ == "__main__":
    unittest.main()
