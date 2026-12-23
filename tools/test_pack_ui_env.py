"""Unit tests for gui.json, font/*.ttf|.otf, and environment.json pack checks."""
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_ui_env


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


if __name__ == "__main__":
    unittest.main()
