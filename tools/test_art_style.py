"""The committed default pack keeps its plates clean: no scattered noise (docs/guides/art-style.md).

Reads the PNGs as they ship, so it needs only Pillow."""
import unittest

from project_files import ROOT

try:
    from PIL import Image
except ImportError:  # some CI jobs have no Pillow
    Image = None

BLOCK = ROOT / "assets/packs/default/textures/block"
# Plates, hand-built blocks and the pale floor and wall: every pixel there is a frame, panel, seam or rivet.
CLEAN = ("rig_*", "plant_plate", "hearth_brick", "hearth_band", "belt_*", "shaft_rod", "iron_block", "copper_block", "plate", "metal_block", "harmony_alloy_block",
         "chest*_latch", "polished_stone", "concrete", "glass")
SIGNS = ("rig_gauge", "rig_screen", "rig_board")  # small drawings of single pixels on purpose
ALLOWED = 8  # four two-by-two rivets leave two lone pixels each


def lone_pixels(tile):
    """Pixels inside the rim that differ from all four neighbours, the mark of random grain."""
    px = tile.load()
    return sum(all(px[x, y] != px[x + dx, y + dy] for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
               for y in range(1, tile.height - 1) for x in range(1, tile.width - 1))


@unittest.skipIf(Image is None, "Pillow is not installed")
class CleanPlates(unittest.TestCase):
    def test_no_scattered_grain(self):
        import art_painted  # 要 Pillow

        names = sorted({path.stem for pattern in CLEAN for path in BLOCK.glob(pattern + ".png")
                        if not path.stem.endswith("_m")} - set(SIGNS) - art_painted.names())
        self.assertGreater(len(names), 40)
        noisy = {}
        for name in names:
            with Image.open(BLOCK / (name + ".png")) as raw:
                count = lone_pixels(raw.convert("RGBA"))
            if count > ALLOWED:
                noisy[name] = count
        self.assertEqual(noisy, {}, "这些贴图撒了噪点；只画边框、嵌板、接缝和铆钉")


if __name__ == "__main__":
    unittest.main()
