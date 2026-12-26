"""核对运行端权重、检查点微调与跨架构蒸馏。"""

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest.mock import patch

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from export_weights import write  # noqa: E402
from model import Net  # noqa: E402
from model_v2 import TsrV2Net  # noqa: E402
from pretrained import initialize_v2, load_model  # noqa: E402
from train_v2 import load_teacher, main  # noqa: E402

WEIGHTS = HERE.parents[2] / "neural" / "weights"
V1 = WEIGHTS / "correct-unet-v1.mwnn"
V2 = WEIGHTS / "correct-tsr-v2.mwnn"


class PretrainedTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_bundled_teachers_and_legacy_checkpoint(self):
        for path, v2 in ((V1, False), (V2, True)):
            teacher, kind = load_teacher(path, torch.device("cpu"))
            self.assertEqual(kind, v2)
            self.assertFalse(teacher.training)
            self.assertTrue(teacher.correct)
        path = self.root / "v1.pt"
        legacy = Net(False)
        torch.save({"route": "scratch", "model": legacy.state_dict()}, path)
        self.assertTrue(torch.equal(load_model(path).head.weight, legacy.head.weight))

    def test_round_trip_all_v2_layouts(self):
        path = self.root / "out.mwnn"
        for correct in (True, False):
            for width, multi in (((24, 32), True), ((16, 24), False)):
                src = TsrV2Net(correct, width, multi)
                write({"arch": src.arch(), "model": src.state_dict()}, path)
                dst = TsrV2Net(correct, width, multi)
                initialize_v2(dst, path)
                for name, value in src.state_dict().items():
                    self.assertTrue(torch.equal(value, dst.state_dict()[name]), name)

    def test_rejects_route_width_or_stage_mismatch(self):
        for net in (TsrV2Net(False), TsrV2Net(True, (16, 24)), TsrV2Net(True, multi_scale=False)):
            with self.assertRaisesRegex(ValueError, "--teacher"):
                initialize_v2(net, V2)
        with self.assertRaisesRegex(ValueError, "--teacher"):
            initialize_v2(TsrV2Net(True), V1)

    def test_rejects_malformed_weights(self):
        path = self.root / "bad.mwnn"
        raw = V2.read_bytes()
        offset = 12 + struct.unpack_from("<I", raw, 8)[0]
        tensors = raw[offset:]
        invalid = [
            raw[1:], raw[:4] + struct.pack("<I", 2) + raw[8:], raw[:15], raw[:-1],
            raw + b"!", raw[:offset] + struct.pack("<f", float("nan")) + tensors[4:],
        ]
        for field, value in (("name", "head.bias"), ("name", "unknown"),
                             ("shape", [False]), ("shape", [1 << 50]),
                             ("shape", [41, 24, 1, 1])):
            header = json.loads(raw[12:offset])
            header["tensors"][0][field] = value
            meta = json.dumps(header).encode()
            invalid.append(raw[:8] + struct.pack("<I", len(meta)) + meta + tensors)
        for i, payload in enumerate(invalid):
            with self.subTest(case=i), self.assertRaises(ValueError):
                path.write_bytes(payload)
                load_model(path)

    def run_training(self, *options):
        argv = ["train_v2.py", str(self.root), str(self.root / "tuned.pt"),
                "--route", "correct", "--steps", "1", "--batch", "1", "--unroll", "2",
                "--device", "cpu", "--amp", "off", "--threads", "1", *map(str, options)]
        with patch.object(sys, "argv", argv), redirect_stdout(StringIO()), redirect_stderr(StringIO()):
            main()

    def test_cli_rejects_conflicting_inputs(self):
        for args in (("--init", V2, "--resume", "x.pt"), ("--resume", V2),
                     ("--init", self.root / "tuned.pt")):
            with self.assertRaises(SystemExit) as error:
                self.run_training(*args)
            self.assertEqual(error.exception.code, 2)

    def test_init_prefers_ema_and_starts_new_optimizer(self):
        source = load_model(V2)
        path = self.root / "base.pt"
        torch.save({"arch": source.arch(), "model": TsrV2Net(True).state_dict(),
                    "ema": source.state_dict(), "step": 80, "opt": {}, "schedule": {}}, path)
        rng = np.random.default_rng(5)
        low, high = (2, 16, 16), (2, 32, 32, 3)
        np.savez(self.root / "clip.npz", depth=np.ones(low), motion=np.zeros((*low, 2)),
                 reactive=np.zeros(low), color=rng.random((*low, 3)), jitter=np.zeros((2, 2), np.float32),
                 reference=rng.random(high), general=rng.random(high), exposure=np.ones(2, np.float32))
        # 零学习率使载入的网络保持不变，能直接比较参数与新建的 EMA。
        self.addCleanup(torch.set_num_threads, torch.get_num_threads())
        self.run_training("--init", path, "--teacher", V1, "--lr", 0)
        tuned = torch.load(self.root / "tuned.pt", map_location="cpu", weights_only=True)
        self.assertEqual(tuned["step"], 1)
        self.assertTrue(tuned["opt"]["state"])
        for name, value in source.state_dict().items():
            self.assertTrue(torch.equal(tuned["model"][name], value))
            torch.testing.assert_close(tuned["ema"][name], value)


if __name__ == "__main__":
    unittest.main()
