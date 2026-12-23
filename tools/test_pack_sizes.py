"""The default pack above 16 px: every tile is redrawn with finer pixels, in the colors of the small one."""
import unittest

try:
    from PIL import ImageStat

    from gen_default_pack import block_groups
    from pack_fine import finer, icon_material, material_of
    from pack_fine_detail import only_enlarged, refine
    from pack_palette import TILE
    from pack_terrain import dirt, planks
except ImportError as missing:  # some jobs collect the tests without Pillow
    raise unittest.SkipTest(f"needs Pillow: {missing}") from missing

SIZE = 32


def average(img):
    seen = img.convert("RGBA")
    return ImageStat.Stat(seen.convert("RGB"), seen.getchannel("A").point(lambda a: 255 * (a > 0))).mean


class PackSizes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.small = block_groups(TILE)
        cls.groups, cls.painted = finer(block_groups(SIZE), cls.small, SIZE)

    def tiles(self):
        for group, small in zip(self.groups, self.small):
            for name, img in group.items():
                yield name, img, small[name]

    def test_every_tile_has_the_size_and_the_names_stay(self):
        for group, small in zip(self.groups, self.small):
            self.assertEqual(set(group), set(small))
        self.assertEqual([n for n, img, _ in self.tiles() if img.width != SIZE], [])

    def test_only_lights_and_small_signs_are_plain_enlargements(self):
        plain = [n for n, img, small in self.tiles() if only_enlarged(img, small) and len(small.convert("RGBA").getcolors()) > 1]
        self.assertEqual([n for n in plain if material_of(n) != "light" and not n.startswith("rig_")], [])

    def test_colors_follow_the_small_tile(self):
        """A pack of another size must not repaint the world: the mean color stays close."""
        far = {}
        for name, img, small in self.tiles():
            gap = max(abs(a - b) for a, b in zip(average(img), average(small)))
            if gap > 32:
                far[name] = round(gap)
        self.assertEqual(far, {})

    def test_refining_keeps_shapes_and_is_repeatable(self):
        for tile in (planks(), dirt()):
            self.assertEqual(refine(tile, 16, "wood"), tile)
            self.assertEqual(refine(tile, 64, "wood", 3).tobytes(), refine(tile, 64, "wood", 3).tobytes())
        self.assertEqual(icon_material("creature_hound_eye"), "skin")


if __name__ == "__main__":
    unittest.main()
