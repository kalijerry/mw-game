import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from tools.real_district.build.offscreen import camera, render


class OffscreenTests(unittest.TestCase):
    def test_transform(self):
        self.assertEqual(camera("above", 12), "above-12 -6.0 69.5 67.0 5 -45 12")
        self.assertAlmostEqual(float(camera("window", 0).split()[2]), 7.1)

    @patch.dict(os.environ, {"MW_AGENT": "1", "MW_PROBE": "1", "MW_FLY": "unrelated"})
    def test_isolation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            world = root / "source"
            world.mkdir()
            (world / "world.txt").write_text("demo")
            game = root / "game"
            game.touch()
            output = root / "photos"

            def fake_run(command, *, env, **kwargs):
                self.assertIn("--snapshot", command)
                self.assertTrue({"MW_AGENT", "MW_PROBE", "MW_FLY"}.isdisjoint(env))
                copy = Path(env["MW_CAMPUS"])
                self.assertNotEqual(copy, world)
                self.assertEqual((copy / "world.txt").read_text(), "demo")
                self.assertEqual((copy / "campus-views.txt").read_text(), camera("above", 12))
                (copy / "world.txt").write_text("edited")
                (output / "district-above-12.png").write_bytes(b"\x89PNG\r\n\x1a\n" + bytes(1024))

            with patch("subprocess.run", side_effect=fake_run):
                render(game, world, output, ["above"], [12])
                with self.assertRaises(ValueError):
                    render(game, world, world / "preview", ["above"], [12])
                with self.assertRaises(FileExistsError):
                    render(game, world, output, ["above"], [12])
            self.assertEqual((world / "world.txt").read_text(), "demo")
            self.assertFalse((world / "campus-views.txt").exists())
            self.assertEqual([p.name for p in output.iterdir()], ["district-above-12.png"])
