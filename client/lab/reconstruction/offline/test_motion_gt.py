"""核对 motion_gt 适配与审计工具的格式、失效标记、留出种子隔离与报错路径。"""

from pathlib import Path
from tempfile import TemporaryDirectory
import json
import unittest

import numpy as np

from dataset import clips
import motion_gt


def _write_clip(root, split, scene, base_seed, path="walk", display=(16, 12), jump=False):
    tag = (4 if split == "validation" else 0) + ("meadow", "rain", "workshop", "turn").index(scene)
    seed = (tag << 61) | base_seed
    folder = Path(root) / split / scene / f"{seed}-{path}"
    w, h = display
    rw, rh = w // 2, h // 2
    frames = []
    for i in range(3):
        fdir = folder / f"{i:04d}"
        fdir.mkdir(parents=True)
        np.zeros((rh, rw, 4), "<f2").tofile(fdir / "color.rgba16f")
        np.full((rh, rw), 0.5, "<f4").tofile(fdir / "depth.f32")
        np.zeros((rh, rw, 2), "<f2").tofile(fdir / "motion.rg16f")
        np.zeros((rh, rw), "u1").tofile(fdir / "reactive.r8")
        np.zeros((h, w, 3), "<f4").tofile(fdir / "reference.rgb32f")
        is_cut = i == 0 or (jump and i == 2)
        eye = [0.0, 4.0, 8.0]
        if path != "still":
            if i == 1:
                eye = [0.1, 4.0, 8.0]
            elif i == 2:
                eye = [12.0, 4.0, 8.0] if jump else [0.2, 4.0, 8.0]
        zero = is_cut or path == "still"
        flow = np.zeros((h, w, 2), "<f2") if zero else np.full((h, w, 2), 0.01, "<f2")
        flow.tofile(fdir / "motion_gt.rg16f")
        frames.append(
            {
                "index": i,
                "seconds": i / 60.0,
                "eye": eye,
                "forward": [0.0, 0.0, -1.0],
                "up": [0.0, 1.0, 0.0],
                "jitter": [0.25, -0.25],
                "reprojection": np.eye(4).ravel().tolist(),
                "near": 0.035,
                "far": 4000.0,
                "fovy": 1.0,
                "delta_ms": 16.666,
                "reset": i == 0,
                "exposure": 1.0,
                "motion_gt_valid": not is_cut,
                "motion_gt_cut": is_cut,
                "motion_gt_invalid_reason": "first_frame" if i == 0 else ("camera_cut" if is_cut else None),
            }
        )
    spec = dict(motion_gt.EXPECTED_SPEC, size=list(display))
    meta = {
        "version": 1,
        "engine": "deadbeef",
        "dirty": False,
        "command": ["mw-lab-reconstruction"],
        "env": {},
        "device": {"name": "cpu", "backend": "test", "driver": "test"},
        "split": split,
        "scene": scene,
        "path": path,
        "seed": seed,
        "display": list(display),
        "render": [rw, rh],
        "linear": True,
        "reference_spp": 4,
        "motion_gt": True,
        "motion_gt_spec": spec,
        "frames": frames,
    }
    (folder / "manifest.json").write_text(json.dumps(meta), encoding="utf-8")
    return folder


class MotionGtAuditTests(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_valid_clip_and_seed_isolation(self):
        _write_clip(self.root, "train", "meadow", 1041, jump=True)
        _write_clip(self.root, "validation", "meadow", 2041, path="still")
        train = clips(self.root, "train")
        val = clips(self.root, "validation")
        report = motion_gt.audit_clip(train[0])
        self.assertEqual(report["valid_frames"], 1)
        self.assertEqual(report["invalid_frames"], 2)
        self.assertEqual(report["motion_gt_bytes"], 3 * 16 * 12 * 4)
        self.assertIn("motion_gt.rg16f", report["available_fields"])
        self.assertTrue(report["remaining_gaps"])
        audit = motion_gt.audit_seed_split(train, val)
        self.assertEqual(audit["base_overlap"], [])

    def test_rejects_overlapping_base_seeds(self):
        _write_clip(self.root, "train", "meadow", 1041)
        _write_clip(self.root, "validation", "rain", 1041)
        with self.assertRaisesRegex(ValueError, "重合"):
            motion_gt.audit_seed_split(clips(self.root, "train"), clips(self.root, "validation"))

    def test_rejects_bad_size_nan_and_nonzero_cut(self):
        folder = _write_clip(self.root, "train", "meadow", 1041, jump=True)
        clip = clips(self.root, "train")[0]
        # 失效帧写入非零值
        np.full((12, 16, 2), 0.1, "<f2").tofile(folder / "0000" / "motion_gt.rg16f")
        with self.assertRaisesRegex(ValueError, "必须为零"):
            motion_gt.audit_clip(clip)
        # NaN
        np.full((12, 16, 2), np.nan, "<f2").tofile(folder / "0000" / "motion_gt.rg16f")
        with self.assertRaisesRegex(ValueError, "非有限"):
            motion_gt.load_motion_gt(clip, 0)
        # 错误分辨率（例如误写低分 render 尺寸）
        np.zeros((6, 8, 2), "<f2").tofile(folder / "0000" / "motion_gt.rg16f")
        with self.assertRaisesRegex(ValueError, "长度"):
            motion_gt.load_motion_gt(clip, 0)

    def test_rejects_missing_flag_or_wrong_spec(self):
        folder = _write_clip(self.root, "train", "meadow", 1041)
        meta_path = folder / "manifest.json"
        meta = json.loads(meta_path.read_text(encoding="utf-8"))
        meta["motion_gt_spec"]["jittered"] = True
        meta_path.write_text(json.dumps(meta), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "jittered"):
            motion_gt.load_motion_gt(clips(self.root, "train")[0], 0)


if __name__ == "__main__":
    unittest.main()
