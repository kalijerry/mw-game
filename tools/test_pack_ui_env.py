"""Unit tests for gui.json (tokens, 9-slice, icons, variants), fonts, and environment.json."""
import json
import shutil
import struct
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_ui_env


def _png_chunk(tag, payload):
    crc = zlib.crc32(tag + payload) & 0xFFFFFFFF
    return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", crc)


def _save_png(path, size=(16, 16), mode="RGBA"):
    path.parent.mkdir(parents=True, exist_ok=True)
    w, h = size
    color_type, bpp = {"RGBA": (6, 4), "RGB": (2, 3), "P": (3, 1)}[mode]
    ihdr = struct.pack(">IIBBBBB", w, h, 8, color_type, 0, 0, 0)
    raw = b"".join(b"\x00" + b"\x00" * (w * bpp) for _ in range(h))
    chunks = [_png_chunk(b"IHDR", ihdr)]
    if mode == "P":
        chunks.append(_png_chunk(b"PLTE", b"\x28\x50\x78"))
    chunks.append(_png_chunk(b"IDAT", zlib.compress(raw)))
    chunks.append(_png_chunk(b"IEND", b""))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + b"".join(chunks))


class UiEnvPackCheckTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_gui_tokens_accept_valid_and_reject_bad(self):
        errors = []
        check_ui_env.check_gui_tokens(
            {"scale": 1.5, "pad": 8, "border": 2, "colors": {"accent": "#33ccff", "tip_bg": "#112233ee"}},
            errors,
        )
        self.assertEqual(errors, [])

        bad = []
        check_ui_env.check_gui_tokens(
            {"scale": 0, "pad": -1, "border": "2", "colors": {"accent": "blue"}},
            bad,
        )
        self.assertEqual(len(bad), 4, bad)

    def test_gui_assets_asymmetric_nine_slice_and_v1_compat(self):
        gui_dir = self.tmp / "textures" / "gui"
        _save_png(gui_dir / "banner.png", size=(24, 12))
        _save_png(gui_dir / "panel.png", size=(16, 16))
        # 非对称切边 top=7, bottom=3 (7+3=10 < 12), left=6, right=2 (6+2=8 < 24)，旧规则 2*7>=12 会误报。
        ok = []
        check_ui_env.check_gui_assets(
            self.tmp,
            {
                "elements": {
                    "panel": {"texture": "panel", "slice": [4, 4, 4, 4]},
                    "title_banner": {"texture": "banner", "slice": [7, 2, 3, 6]},
                }
            },
            ok,
        )
        self.assertEqual(ok, [])

        bad = []
        check_ui_env.check_gui_assets(
            self.tmp,
            {
                "elements": {
                    "too_tall": {"texture": "banner", "slice": [8, 2, 4, 2]},
                    "too_wide": {"texture": "banner", "slice": [2, 12, 2, 12]},
                    "neg": {"texture": "panel", "slice": [-1, 2, 2, 2]},
                }
            },
            bad,
        )
        self.assertEqual(len(bad), 3, bad)

    def test_gui_assets_icons_and_variants_validation(self):
        gui_dir = self.tmp / "textures" / "gui"
        _save_png(gui_dir / "panel.png", size=(16, 16))
        _save_png(gui_dir / "panel_light.png", size=(16, 16))
        _save_png(gui_dir / "icon_close.png", size=(12, 12))
        _save_png(gui_dir / "icon_gear.png", size=(12, 12))
        _save_png(gui_dir / "bad_rgb.png", size=(12, 12), mode="RGB")

        ok = []
        check_ui_env.check_gui_assets(
            self.tmp,
            {
                "elements": {"panel": {"texture": "panel", "slice": [4, 4, 4, 4]}},
                "icons": {
                    "close": "icon_close",
                    "gear": {"texture": "icon_gear", "tint": True},
                },
                "variants": {
                    "light": {
                        "elements": {"panel": {"texture": "panel_light", "slice": [4, 4, 4, 4]}},
                        "icons": {"close": {"texture": "icon_close", "tint": False}},
                    },
                    "classic": {},
                },
            },
            ok,
        )
        self.assertEqual(ok, [])

        bad = []
        check_ui_env.check_gui_assets(
            self.tmp,
            {
                "icons": {
                    "bad_tint": {"texture": "icon_gear", "tint": "yes"},
                    "missing": "no_such_icon",
                    "rgb_only": "bad_rgb",
                },
                "variants": {
                    "neon": {"elements": {}},
                },
            },
            bad,
        )
        self.assertEqual(len(bad), 4, bad)

    def test_vector_fonts_validate_sfnt_header(self):
        font_dir = self.tmp / "font"
        font_dir.mkdir()
        (font_dir / "good.ttf").write_bytes(b"\x00\x01\x00\x00" + b"\x00" * 16)
        (font_dir / "good.otf").write_bytes(b"OTTO" + b"\x00" * 16)
        (font_dir / "default.png").write_bytes(b"ignored")
        errors = []
        check_ui_env.check_vector_fonts(self.tmp, errors)
        self.assertEqual(errors, [])

        (font_dir / "broken.ttf").write_bytes(b"nope")
        bad = []
        check_ui_env.check_vector_fonts(self.tmp, bad)
        self.assertTrue(any("broken.ttf" in e for e in bad), bad)

    def test_environment_validates_colors_and_ranges(self):
        env_path = self.tmp / "environment.json"
        env_path.write_text(
            json.dumps({
                "sky": {"day": "#8fb8e8", "dusk": "#e8935a", "night": "#10142a"},
                "fog": {"color": "#a9bde0", "start": 0.4, "end": 0.9},
                "ambient_occlusion": 0.55,
                "tone": {"contrast": 1.1, "saturation": 1.05},
                "water_color": "#2288aa",
            }),
            encoding="utf-8",
        )
        errors = []
        check_ui_env.check_environment(self.tmp, errors)
        self.assertEqual(errors, [])

        env_path.write_text(
            json.dumps({
                "sun_color": "#zzz",
                "fog": {"start": 0.9, "end": 0.5},
                "ambient_occlusion": 2.0,
                "tone": {"contrast": 0},
            }),
            encoding="utf-8",
        )
        bad = []
        check_ui_env.check_environment(self.tmp, bad)
        self.assertEqual(len(bad), 4, bad)

    def test_pack_gui_deterministic_across_sizes_and_valid(self):
        try:
            import pack_gui
            from pack_palette import save
        except ImportError:
            self.skipTest("Pillow is not installed")
        for size in (16, 32, 64):
            k = size // 16
            first, second = pack_gui.gui_tiles(size), pack_gui.gui_tiles(size)
            self.assertEqual(set(first), set(second))
            for name in first:
                self.assertEqual(first[name].tobytes(), second[name].tobytes(), f"{name}@{size}")
            root = self.tmp / f"s{size}"
            for name, img in first.items():
                save(img, root / "textures" / "gui" / f"{name}.png")
            manifest = pack_gui.gui_manifest(k)
            errors = []
            check_ui_env.check_gui_tokens(manifest, errors)
            check_ui_env.check_gui_assets(root, manifest, errors)
            self.assertEqual(errors, [], f"size={size}: {errors}")
            self.assertEqual(len(manifest["icons"]), 24)
            self.assertIn("light", manifest["variants"])


if __name__ == "__main__":
    unittest.main()
