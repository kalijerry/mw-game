"""The realistic tiles shrunk back to the pixel pack must show the pixel pack's colors."""
import unittest
from pathlib import Path

try:
    from PIL import Image

    from pack_hd import grow, mismatch
except ImportError as missing:  # some jobs collect the tests without Pillow and numpy
    raise unittest.SkipTest(f"needs Pillow and numpy: {missing}") from missing

BASE = Path(__file__).resolve().parents[1] / "assets/packs/default/sizes/32/textures/block"
SAMPLES = {"grass_top": "grass", "dirt": "soil", "stone": "stone", "deco_stone_brick": "brick",
           "planks": "wood", "log_side": "bark", "leaves": "leaf", "ice": "glass"}


class GrownTiles(unittest.TestCase):
    def test_every_pixel_keeps_its_average_color(self):
        for name, material in SAMPLES.items():
            with self.subTest(name):
                base = Image.open(BASE / f"{name}.png")
                tile, _ = grow(base, Image.open(BASE / f"{name}_m.png"), material, 7)
                self.assertEqual(tile.width, base.width * 8)
                off, cover = mismatch(tile, base)
                self.assertLess(off.max(), 2.0)
                self.assertLess(cover, 0.05)
