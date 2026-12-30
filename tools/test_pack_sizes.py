"""The default pack above 16 px: every tile is redrawn with finer pixels, in the colors of the small one."""
import tempfile
import unittest
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

try:
    from PIL import Image, ImageStat

    import check_pack
    import pack_compose
    import texture_art
    from gen_default_pack import FINER, block_groups, generate
    from pack_digest import file_digest
    from pack_fine import finer, icon_material, material_of
    from pack_fine_detail import only_enlarged, refine
    from pack_palette import TILE
    from pack_terrain import dirt, planks
except ImportError as missing:  # some jobs collect the tests without Pillow
    raise unittest.SkipTest(f"needs Pillow: {missing}") from missing

SIZE = 32
PACK = Path(__file__).resolve().parent.parent / "assets/packs/default"


def files(root):
    return {p.relative_to(root).as_posix(): file_digest(p) for p in Path(root).rglob("*") if p.is_file()}


def average(img):
    seen = img.convert("RGBA")
    return ImageStat.Stat(seen.convert("RGB"), seen.getchannel("A").point(lambda a: 255 * (a > 0))).mean


class PackSizes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.small = block_groups(TILE)
        cls.groups, _ = finer(block_groups, SIZE)

    def test_the_shipped_sizes_match_the_generator(self):
        """Each size is generated once, as a whole pack; matching the committed bytes also shows it is repeatable."""
        with tempfile.TemporaryDirectory() as tmp, ProcessPoolExecutor(len(FINER)) as pool:
            packs = [Path(tmp) / str(size) for size in FINER]
            # 原件改过的 16 那张，没单独画细尺寸的由它放大
            changed = generate(Path(tmp) / "16") if texture_art.sources("default") else set()
            list(pool.map(generate, packs, FINER, [None] * len(FINER), [changed] * len(FINER)))
            made = {f"{size}/textures/{name}": data for size, pack in zip(FINER, packs) for name, data in files(pack / "textures").items()
                    if name.startswith(("block/", "item/"))}
            shipped = files(PACK / "sizes")
            kept = {name: data for name, data in shipped.items() if int(name.split("/")[0]) in FINER}
            # 脚本不画的尺寸只能来自画师的原件
            drawn = {f"{int(key.split('/')[1])}/textures/{key.split('/', 2)[2]}.png" for key in texture_art.sources("default")
                     if key.startswith("sizes/") and int(key.split("/")[1]) not in FINER}
            self.assertEqual({n for n in shipped if n not in kept and n.endswith(".png")}, drawn)
            self.assertEqual(set(made), set(kept))
            self.assertEqual([name for name in made if made[name] != kept[name]], [], "run tools/gen_default_pack.py")
            for size, pack in zip(FINER, packs):
                self.whole_pack_is_valid(pack, size)
        names = {name for name in files(PACK) if name.startswith(("textures/block/", "textures/item/"))}
        for size in FINER:
            self.assertEqual({n for n in names if n.endswith(".png")}, {n.split("/", 1)[1] for n in kept if n.startswith(f"{size}/") and n.endswith(".png")})

    def whole_pack_is_valid(self, pack, size):
        self.assertEqual(check_pack.check_pack(pack), [])
        block = pack / "textures" / "block"
        for name in ("generator_front", "cable_t7_arm"):
            with Image.open(block / f"{name}.png") as im:
                self.assertEqual(im.size, (size, size), name)
        self.assertEqual(pack_compose.compose(pack, "ingot", "iron").size, (size, size))
        if size == SIZE:  # finer pixels of its own, not an enlarged 16 px tile
            with Image.open(block / "press_front.png") as raw:
                native = raw.convert("RGBA")
            with Image.open(PACK / "textures" / "block" / "press_front.png") as raw:
                enlarged = raw.convert("RGBA").resize((size, size), Image.NEAREST)
            self.assertNotEqual(native.tobytes(), enlarged.tobytes())
            self.assertGreater(len(set(native.getdata())), len(set(enlarged.getdata())))

    def tiles(self):
        for group, small in zip(self.groups, self.small):
            for name, img in group.items():
                yield name, img, small[name]

    def test_every_tile_has_the_size_and_the_names_stay(self):
        for group, small in zip(self.groups, self.small):
            self.assertEqual(set(group), set(small))
        # 手画机器的整块贴图是四层大小。
        self.assertEqual([n for n, img, _ in self.tiles() if img.width != SIZE * (4 if n.startswith("rig_art_") else 1)], [])

    def test_only_lights_and_small_signs_are_plain_enlargements(self):
        plain = [n for n, img, small in self.tiles() if only_enlarged(img, small) and len(small.convert("RGBA").getcolors()) > 1]
        self.assertEqual([n for n in plain if material_of(n) != "light"], [])

    def test_colors_follow_the_small_tile(self):
        """A pack of another size must not repaint the world: the mean color stays close."""
        far = {}
        for name, img, small in self.tiles():
            gap = max(abs(a - b) for a, b in zip(average(img), average(small)))
            if gap > 32:
                far[name] = round(gap)
        self.assertEqual(far, {})

    def test_wide_tiles_wrap(self):
        """Wood must not show a line where two blocks meet."""
        tiles = {name: img for name, img, _ in self.tiles()}
        for name in ("planks", "dark_wood", "ladder_rail", "log_redwood_side", "stone", "marble"):
            px = tiles[name].convert("L").load()
            steps = [sum(abs(px[x, y] - px[(x + 1) % SIZE, y]) for y in range(SIZE)) for x in range(SIZE)]
            self.assertLessEqual(steps[-1], 1.35 * max(steps[:-1]), name)

    def test_dark_grooves_survive(self):
        """Slits and frames of dark panels lie close in color and must not smear into each other."""
        for group, small in zip(self.groups, self.small):
            for name in ("rack_side", "monitor_front", "camera_side"):
                if name in group:
                    fine, tile = group[name].convert("L"), small[name].convert("L")
                    self.assertGreater(len(set(fine.tobytes())), 1)
                    middle = [abs(fine.getpixel((x * 2, y * 2)) - tile.getpixel((x, y))) for y in range(16) for x in range(16)]
                    self.assertLess(sum(middle) / 256, 6, name)

    def test_refining_keeps_shapes_and_is_repeatable(self):
        for tile in (planks(), dirt()):
            self.assertEqual(refine(tile, 16, "wood"), tile)
            self.assertEqual(refine(tile, 64, "wood", 3).tobytes(), refine(tile, 64, "wood", 3).tobytes())
        self.assertEqual(icon_material("creature_hound_eye"), "skin")


if __name__ == "__main__":
    unittest.main()
