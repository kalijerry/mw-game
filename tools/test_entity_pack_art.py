"""生物、人物与工程文件互转的往返检查（要 Pillow）。"""
import base64
import io
import json
import tempfile
import unittest
from pathlib import Path

try:
    from PIL import Image
except ImportError:  # 命名检查那个任务不装 Pillow；材质包检查会跑到这里
    raise unittest.SkipTest("Pillow is not installed")

from entity_art import ART, FOLDERS, PLAYER_SLOTS, apply, baseline, read
from entity_model_export import project
from rig_model_import import ModelError
import outfit_art
import outfit_model_export

BASE = baseline()


def written(folder, kind, key, change=lambda model: None):
    model = project(BASE, kind, key)
    change(model)
    path = folder / FOLDERS[kind] / f"{key}.bbmodel"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(model), "utf-8")
    return path


def repaint(slot):
    def change(model):
        buffer = io.BytesIO()
        Image.new("RGBA", (16, 16), (1, 2, 3, 255)).save(buffer, "PNG")
        texture = next(t for t in model["textures"] if t["name"] == slot + ".png")
        texture["source"] = "data:image/png;base64," + base64.b64encode(buffer.getvalue()).decode()
    return change


class RoundTrip(unittest.TestCase):
    def test_every_model_comes_back_unchanged(self):
        with tempfile.TemporaryDirectory() as tmp:
            for kind in FOLDERS:
                for key, entry in BASE.models[kind].items():
                    with self.subTest(key):
                        _, back, painted = read(BASE, written(Path(tmp), kind, key))
                        self.assertEqual(back, entry)
                        self.assertEqual(painted, {})

    def test_edits_reach_the_pack(self):
        def grow(model):
            next(e for e in model["elements"] if e["name"] == "body")["to"][1] += 2

        with tempfile.TemporaryDirectory() as tmp:
            art, out = Path(tmp) / "art", Path(tmp) / "pack"
            written(art, "creatures", "fowl", grow)
            written(art, "creatures", "boar", repaint("coat"))
            (out / "models").mkdir(parents=True)
            (out / "textures" / "item").mkdir(parents=True)
            book = {"format": 1, "unit": 40, "models": BASE.models["creatures"]}
            (out / "models" / "creatures.json").write_text(json.dumps(book), "utf-8")
            apply(out, 32, art)
            models = json.loads((out / "models" / "creatures.json").read_text("utf-8"))["models"]
            body = next(p for p in models["fowl"]["parts"] if p["name"] == "body")
            self.assertEqual(body["to"][1], 23)
            # 共用色板上的改动另起一张，别的动物不受影响。
            self.assertEqual(models["boar"]["tiles"][0], "base:creature_boar_coat")
            with Image.open(out / "textures" / "item" / "creature_boar_coat.png") as skin:
                self.assertEqual(skin.size, (32, 32))

    def test_rotated_part_is_refused(self):
        def turn(model):
            model["elements"][0]["rotation"] = [0, 45, 0]

        with tempfile.TemporaryDirectory() as tmp, self.assertRaisesRegex(ModelError, "不能转角度"):
            read(BASE, written(Path(tmp), "players", "smith", turn))

    def test_committed_art_can_enter_the_game(self):
        for sub in FOLDERS.values():
            for path in sorted((ART / sub).glob("*.bbmodel")):
                with self.subTest(path.name):
                    (outfit_art.read if outfit_art.is_outfit(BASE, path) else read)(BASE, path)


def dressed(folder, key, change=lambda model: None):
    entry = outfit_art.wardrobe()[key]
    bones, body, pictures = outfit_art.style_look(BASE, entry["style"], folder)
    model = outfit_model_export.project(key, entry, bones, body, pictures, PLAYER_SLOTS)
    change(model)
    path = folder / "players" / f"{key}.bbmodel"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(model), "utf-8")
    return path


class Outfits(unittest.TestCase):
    def test_every_outfit_comes_back_unchanged(self):
        with tempfile.TemporaryDirectory() as tmp:
            for key, entry in outfit_art.wardrobe().items():
                with self.subTest(key):
                    _, back, warnings = outfit_art.read(BASE, dressed(Path(tmp), key), Path(tmp))
                    self.assertEqual(back, entry)
                    self.assertEqual(warnings, [])

    def test_edits_reach_the_wardrobe(self):
        def lengthen(model):
            next(e for e in model["elements"] if e["name"] == "bridge")["to"][1] += 2
            next(g for g in model["groups"] if g["name"] == "crown_l")["rotation"] = [0, 0, 30]

        with tempfile.TemporaryDirectory() as tmp:
            art, out = Path(tmp) / "art", Path(tmp) / "pack"
            dressed(art, "dawnwing", lengthen)
            (out / "models").mkdir(parents=True)
            (out / "models" / "wardrobe.json").write_bytes(outfit_art.WARDROBE.read_bytes())
            apply(out, 16, art)
            outfit_art.apply(out, art)
            changed = json.loads((out / "models" / "wardrobe.json").read_text("utf-8"))["models"]["dawnwing"]
            self.assertEqual(next(p for p in changed["parts"] if p["name"] == "bridge")["to"][1], 57)
            self.assertEqual(next(j for j in changed["joints"] if j["name"] == "crown_l")["keys"], [[0, 0, 0, 30]])

    def test_broken_loop_is_refused(self):
        def jump(model):
            frames = next(iter(model["animations"][0]["animators"].values()))["keyframes"]
            frames[-1]["data_points"][0]["x"] = 40

        with tempfile.TemporaryDirectory() as tmp, self.assertRaisesRegex(ModelError, "首尾"):
            outfit_art.read(BASE, dressed(Path(tmp), "dawnwing", jump), Path(tmp))


if __name__ == "__main__":
    unittest.main()
