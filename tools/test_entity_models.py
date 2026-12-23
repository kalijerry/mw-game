"""Unit tests for tools/check_entity_models.py."""
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_entity_models


def _write_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data), encoding="utf-8")


class EntityModelCheckTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_default_pack_models_pass(self):
        errors = []
        default = Path(__file__).resolve().parent.parent / "assets" / "packs" / "default"
        check_entity_models.check_entity_models(default, errors)
        self.assertEqual(errors, [])

    def test_rejects_bad_creature_fields(self):
        _write_json(self.tmp / "models" / "creatures.json", {
            "format": 1,
            "unit": 40,
            "models": {
                "hound": {
                    "lie_drop": -2,
                    "bones": {
                        "head": {"parent": "tail"},
                        "tail": {"parent": "head"},
                    },
                    "parts": [
                        {"name": "inv", "parent": "body", "from": [2, 0, 0], "to": [1, 2, 2], "texture": "coat"},
                        {"name": "bad_uv", "parent": "body", "from": [0, 0, 0], "to": [1, 1, 1], "texture": "coat", "uv": [0.8, 0, 0.2, 1]},
                        {"name": "missing_face", "parent": "body", "from": [0, 0, 0], "to": [1, 1, 1], "faces": {"front": "eye"}},
                    ],
                },
                "mystery": {"parts": []},
            },
        })
        errors = []
        check_entity_models.check_entity_models(self.tmp, errors)
        text = "\n".join(errors)
        for needle in ("lie_drop", "cycle", "from < to", "uv", "not all 6 faces", "unknown model"):
            self.assertIn(needle, text, text)

    def test_rejects_bad_player_extends_and_missing_texture(self):
        (self.tmp / "textures" / "item").mkdir(parents=True)
        _write_json(self.tmp / "models" / "players.json", {
            "format": 1,
            "unit": 40,
            "models": {
                "smith": {
                    "extends": "smith",
                    "parts": [
                        {"name": "chest", "parent": "torso", "from": [-4, 40, -2], "to": [4, 52, 2], "texture": "coat"},
                    ],
                },
            },
        })
        errors = []
        check_entity_models.check_entity_models(self.tmp, errors)
        text = "\n".join(errors)
        self.assertIn("extends cycle", text)
        self.assertIn("missing texture item/player_smith_coat", text)


if __name__ == "__main__":
    unittest.main()
