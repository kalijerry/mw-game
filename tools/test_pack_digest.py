"""Unit tests for canonical PNG pixel digests in tools/pack_digest.py."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
try:
    from PIL import Image
except ImportError:  # naming workflow runs without Pillow
    raise unittest.SkipTest("Pillow is not installed")

from pack_digest import EXPECTED_PILLOW, file_digest, pillow_hint, raw_tree_digest, tree_digest


def _sample_rgba(size=(8, 8)):
    img = Image.new("RGBA", size)
    for y in range(size[1]):
        for x in range(size[0]):
            img.putpixel((x, y), ((x * 29) % 256, (y * 37) % 256, ((x + y) * 19) % 256, 255))
    return img


class PackDigestTests(unittest.TestCase):
    def test_png_digest_ignores_zlib_compression_level(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp) / "a", Path(tmp) / "b"
            a.mkdir()
            b.mkdir()
            img = _sample_rgba()
            img.save(a / "tile.png", format="PNG", compress_level=0)
            img.save(b / "tile.png", format="PNG", compress_level=9)
            self.assertNotEqual(raw_tree_digest(a), raw_tree_digest(b))
            self.assertEqual(tree_digest(a), tree_digest(b))

    def test_png_digest_detects_pixel_mode_and_size_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            base = _sample_rgba()
            base.save(root / "base.png", format="PNG")
            base_hash = file_digest(root / "base.png")

            changed = base.copy()
            r, g, b, a = changed.getpixel((3, 4))
            changed.putpixel((3, 4), (r ^ 1, g, b, a))
            changed.save(root / "pixel.png", format="PNG")
            self.assertNotEqual(base_hash, file_digest(root / "pixel.png"))

            base.convert("RGB").save(root / "mode.png", format="PNG")
            self.assertNotEqual(base_hash, file_digest(root / "mode.png"))

            base.resize((8, 9), Image.NEAREST).save(root / "size.png", format="PNG")
            self.assertNotEqual(base_hash, file_digest(root / "size.png"))

    def test_non_png_hashes_raw_bytes_and_skip_top_filters(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "lang").mkdir()
            (root / "lang" / "zh.json").write_text("{}", encoding="utf-8")
            (root / "pack.json").write_text('{"a": 1}\n', encoding="utf-8")
            d1 = tree_digest(root, skip_top=("lang",))
            self.assertEqual(list(d1.keys()), ["pack.json"])
            (root / "pack.json").write_text('{"a": 2}\n', encoding="utf-8")
            d2 = tree_digest(root, skip_top=("lang",))
            self.assertNotEqual(d1["pack.json"], d2["pack.json"])

    def test_pillow_hint_matches_pinned_version(self):
        self.assertEqual(pillow_hint(EXPECTED_PILLOW), "")
        hint = pillow_hint("11.0.0")
        self.assertIn("11.0.0", hint)
        self.assertIn(EXPECTED_PILLOW, hint)


if __name__ == "__main__":
    unittest.main()
