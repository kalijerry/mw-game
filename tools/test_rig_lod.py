"""机器中远档低模导出、校验与 `art/` 覆盖打包测试。"""
import base64
import importlib.util
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import rig_art
from pack_rig_topics import topics
from rig_lod_simplify import CHECK_AABB_TOL, simplify_rig, validate_lod_override
from rig_model_export import embed

HAS_PIL = importlib.util.find_spec("PIL") is not None

ROOT = Path(__file__).resolve().parent.parent


def _box_rig(box=(0, 0, 0, 16, 16, 16), extra_solids=()):
    solids = [{"box": list(box), "tex": {"all": "rig_stone"}}, *extra_solids]
    return {"size": [1, 1, 1], "groups": [{"solids": solids}]}


def _tiny_png_data_url(color=(255, 0, 0, 255)):
    from PIL import Image

    buf = io.BytesIO()
    Image.new("RGBA", (16, 16), color).save(buf, "PNG")
    return "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode()


class RigLodTest(unittest.TestCase):
    def test_split_lod_only_matches_explicit_suffixes(self):
        self.assertEqual(rig_art.split_lod("antenna_mid"), ("antenna_mid", None))
        self.assertEqual(rig_art.split_lod("grid_wire_far"), ("grid_wire_far", None))
        self.assertEqual(rig_art.split_lod("_lod_mid"), ("_lod_mid", None))
        self.assertEqual(rig_art.split_lod("toy_lod_mid"), ("toy", "mid"))
        self.assertEqual(rig_art.split_lod("toy_lod_far"), ("toy", "far"))

    def test_simplify_rig_filters_trim_reduces_drum_and_preserves_states(self):
        rig = {
            "size": [2, 2, 2],
            "groups": [
                {
                    "solids": [
                        {"box": [0, 0, 0, 24, 24, 24], "tex": {"all": "rig_stone"}, "hide": ["north"]},
                        {"box": [4, 4, 4, 5, 5, 6], "tex": {"all": "rig_stone"}, "use": "trim"},
                        {"drum": {"axis": "y", "at": [12, 0, 12], "radius": 6, "hollow": 4, "span": [0, 16], "sides": 16}, "tex": {"all": "rig_stone"}},
                    ]
                },
                {
                    "when": ["fault"],
                    "solids": [{"box": [6, 6, 6, 7, 7, 7], "tex": {"all": "rig_light"}, "glow": True, "use": "trim"}],
                },
            ],
        }
        mid = simplify_rig(rig, "mid")
        self.assertEqual(len(mid["groups"][0]["solids"]), 2)
        self.assertNotIn("hide", mid["groups"][0]["solids"][0])
        self.assertEqual(mid["groups"][0]["solids"][1]["drum"]["sides"], 8)
        self.assertEqual(len(mid["groups"][1]["solids"]), 1)

        far = simplify_rig(rig, "far")
        self.assertEqual(len(far["groups"][0]["solids"]), 1)
        self.assertEqual(len(far["groups"][1]["solids"]), 1)
        self.assertLessEqual(validate_lod_override("t", rig, mid, "mid"), CHECK_AABB_TOL["mid"])
        self.assertLessEqual(validate_lod_override("t", rig, far, "far"), CHECK_AABB_TOL["far"])

    def test_validate_lod_override_rejects_drift_and_missing_state(self):
        base = {
            "size": [1, 1, 1],
            "groups": [
                {"when": ["run"], "solids": [{"box": [0, 0, 0, 16, 16, 16], "tex": {"all": "rig_stone"}}]},
                {"when": ["fault"], "solids": [{"box": [0, 0, 0, 16, 16, 16], "tex": {"all": "rig_stone"}}]},
            ],
        }
        missing_fault = {"size": [1, 1, 1], "groups": [base["groups"][0]]}
        with self.assertRaisesRegex(ValueError, "fault"):
            validate_lod_override("toy_lod_far.bbmodel", base, missing_fault, "far")

        drifted = _box_rig((0, 0, 0, 30, 16, 16))
        with self.assertRaisesRegex(ValueError, "x.max"):
            validate_lod_override("toy_lod_mid.bbmodel", _box_rig(), drifted, "mid")

    @unittest.skipUnless(HAS_PIL, "Pillow is not installed")
    def test_export_edit_check_and_apply_round_trip(self):
        from gen_rigs import dump

        all_rigs = {n: make for module in topics().values() for n, make in module.RIGS.items()}
        name = next(n for n in sorted(all_rigs) if len(all_rigs[n]()["groups"]) >= 1)
        base_rig = all_rigs[name]()
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "machines"
            cmd = [sys.executable, "-B", str(ROOT / "tools/rig_model.py")]
            res = subprocess.run([*cmd, "export", name, "--lod", "far", str(folder)], capture_output=True, text=True, check=True)
            out_path = Path(res.stdout.strip())
            self.assertEqual(out_path.name, f"{name}_lod_far.bbmodel")

            # 修改一个立方体的微调坐标，确认 check 通过且不超外框。
            model = json.loads(out_path.read_text("utf-8"))
            cube = next((e for e in model["elements"] if e["type"] == "cube"), None)
            if cube is not None:
                cube["to"][0] += 0.5
                out_path.write_text(json.dumps(model), "utf-8")

            checked = subprocess.run([*cmd, "check", str(out_path)], capture_output=True, text=True, check=True)
            self.assertIn("可以进游戏", checked.stdout)
            self.assertIn(f"覆盖 {name} 的 far 档", checked.stdout)

            # 越界修改应被 check 拒绝。
            bad_path = folder / f"{name}_lod_mid.bbmodel"
            bad_model = embed(f"{name}_lod_mid", _box_rig((0, 0, 0, base_rig["size"][0] * 16 + 20, 16, 16)), {})
            bad_path.write_text(json.dumps(bad_model), "utf-8")
            bad = subprocess.run([*cmd, "check", str(bad_path)], capture_output=True, text=True)
            self.assertNotEqual(bad.returncode, 0)
            self.assertIn("外框", bad.stderr)
            bad_path.unlink()

            # 缺基础造型的覆盖文件应被 check 与 apply 同时拒绝。
            orphan = folder / "no_such_rig_lod_far.bbmodel"
            orphan.write_text(json.dumps(embed("no_such_rig_lod_far", _box_rig(), {})), "utf-8")
            miss = subprocess.run([*cmd, "check", str(orphan)], capture_output=True, text=True)
            self.assertNotEqual(miss.returncode, 0)
            self.assertIn("找不到对应的精细造型", miss.stderr)
            with self.assertRaises(Exception):
                rig_art.apply({"t": type("T", (), {"RIGS": {name: lambda: base_rig}})}, Path(tmp))
            orphan.unlink()

            # rig_art.apply 挂载 lod_far 并保持 dump 可序列化。
            modules = rig_art.apply({"t": type("T", (), {"RIGS": {name: lambda: base_rig}})}, Path(tmp))
            applied = modules["t"].RIGS[name]()
            self.assertIn("lod_far", applied)
            self.assertNotIn("lod_mid", applied)
            dumped = dump({name: applied})
            self.assertIn('"lod_far":', dumped)

    @unittest.skipUnless(HAS_PIL, "Pillow is not installed")
    def test_lod_unwrapped_sheet_uses_own_tile_prefix(self):
        try:
            import PIL  # noqa: F401
        except ImportError:
            self.skipTest("Pillow is not installed")
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "machines"
            folder.mkdir()
            lod_path = folder / "toy_lod_far.bbmodel"
            model = embed("toy_lod_far", _box_rig((0, 0, 0, 16, 16, 16)), {})
            model["textures"] = [{
                "uuid": "00000000-0000-0000-0000-000000000001",
                "id": "0",
                "name": "sheet.png",
                "width": 16,
                "height": 16,
                "uv_width": 16,
                "uv_height": 16,
                "source": _tiny_png_data_url(),
            }]
            for face in model["elements"][0]["faces"].values():
                face["texture"] = 0
                face["uv"] = [0, 0, 16, 16]
            lod_path.write_text(json.dumps(model), "utf-8")

            sheets = rig_art.sheet_tiles(16, Path(tmp))
            self.assertIn("rig_art_toy_lod_far_0", sheets)
            self.assertNotIn("rig_art_toy_0", sheets)


if __name__ == "__main__":
    unittest.main()
