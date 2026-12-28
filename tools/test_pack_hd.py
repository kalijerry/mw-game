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
           "planks": "wood", "log_side": "bark", "leaves": "leaf", "ice": "glass",
           "brick": "brick", "deco_quartz_chiseled": "chiseled", "ore_bauxite": "ore"}


class GrownTiles(unittest.TestCase):
    def test_every_pixel_keeps_its_average_color(self):
        import art_painted

        painted = art_painted.names()
        for name, material in SAMPLES.items():
            if name in painted:
                continue
            with self.subTest(name):
                base = Image.open(BASE / f"{name}.png")
                tile, _ = grow(base, Image.open(BASE / f"{name}_m.png"), material, 7)
                self.assertEqual(tile.width, base.width * 8)
                off, cover = mismatch(tile, base)
                self.assertLess(off.max(), 2.0)
                self.assertLess(cover, 0.05)

    def test_no_piece_of_a_grass_card_floats(self):
        base = Image.open(BASE / "meadow_sward.png")
        tile, _ = grow(base, Image.open(BASE / "meadow_sward_m.png"), "sward", 7)
        for side in (512, 256, 128):
            with self.subTest(side):
                small = tile.resize((side, side), Image.BOX).getchannel("A")
                solid = {(x, y) for y in range(side) for x in range(side) if small.getpixel((x, y)) >= 128}
                # flood up from the ground of both rows of clumps
                stack = [p for p in solid if p[1] in (side // 2 - 1, side - 1)]
                reached = set(stack)
                while stack:
                    x, y = stack.pop()
                    for dx in (-1, 0, 1):
                        for dy in (-1, 0, 1):
                            near = ((x + dx) % side, y + dy)
                            if near in solid and near not in reached:
                                reached.add(near)
                                stack.append(near)
                self.assertEqual(len(solid - reached), 0)
