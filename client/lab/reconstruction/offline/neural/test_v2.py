"""验证 V2 架构、MACs 预算、4K 显存预算、复合损失、EMA、蒸馏与权重导出。"""

from pathlib import Path
import struct
import sys
import tempfile
import unittest

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from export_weights import write as export_mwnn  # noqa: E402
from model import Net  # noqa: E402
from model_v2 import (  # noqa: E402
    ARCH_V2_CORRECT,
    ARCH_V2_SCRATCH,
    LATENT_CHANNELS,
    TsrV2Net,
    count_v2,
    estimate_v2_vram_mib,
    restore_v2,
)
from train_v2 import EMA, build_lr_schedule, composite_loss  # noqa: E402


def _fake_frame(batch=2, h=32, w=32):
    return {
        "color": torch.rand(batch, 3, h, w),
        "depth": 1.0 + torch.rand(batch, 1, h, w) * 20.0,
        "motion": (torch.rand(batch, 2, h, w) - 0.5) * 2.0,
        "reactive": (torch.rand(batch, 1, h, w) > 0.8).float(),
        "general": torch.rand(batch, 3, 2 * h, 2 * w),
        "reference": torch.rand(batch, 3, 2 * h, 2 * w),
        "jitter": torch.rand(batch, 2) - 0.5,
    }


class TestTsrV2(unittest.TestCase):
    def test_macs_and_4k_vram_budgets(self):
        for correct in (True, False):
            std = TsrV2Net(correct, (24, 32), multi_scale=True)
            lite = TsrV2Net(correct, (16, 24), multi_scale=False)
            self.assertLessEqual(count_v2(std), 12000)
            self.assertLessEqual(count_v2(lite), 6500)
            self.assertLessEqual(estimate_v2_vram_mib((24, 32), correct), 220.0)
            self.assertLessEqual(estimate_v2_vram_mib((16, 24), correct), 220.0)

    def test_recurrent_latent_and_odd_sizes(self):
        for correct in (True, False):
            net = TsrV2Net(correct, (24, 32), multi_scale=True).eval()
            h = d = l = None
            for _ in range(3):
                f = _fake_frame(batch=2, h=34, w=42)
                h, d, l = net(f, h, d, l)
                self.assertEqual(tuple(h.shape), (2, 3, 68, 84))
                self.assertEqual(tuple(l.shape), (2, LATENT_CHANNELS, 17, 21))
                self.assertTrue(torch.isfinite(h).all())
                self.assertTrue(torch.isfinite(l).all())

    def test_composite_loss_ema_and_distillation(self):
        student = TsrV2Net(True, (16, 24), multi_scale=False)
        teacher_v2 = TsrV2Net(True, (24, 32), multi_scale=True).eval()
        teacher_v1 = Net(True, (12, 24, 32)).eval()
        seq = [_fake_frame(batch=1, h=24, w=24) for _ in range(4)]
        opt = torch.optim.AdamW(student.parameters(), lr=1e-3)
        sched = build_lr_schedule(opt, 10)
        ema = EMA(student, decay=0.9)

        loss_v2, parts = composite_loss(student, seq, teacher_v2, True, kd_weight=0.5)
        self.assertGreater(parts["kd"], 0.0)
        self.assertGreater(parts["hf"], 0.0)
        loss_v2.backward()
        opt.step()
        sched.step()
        ema.update(student, 0)

        opt.zero_grad()
        loss_v1, _ = composite_loss(student, seq, teacher_v1, False, kd_weight=0.3)
        loss_v1.backward()
        self.assertTrue(torch.isfinite(loss_v1))

    def test_mwnn_export_and_restore(self):
        for correct, arch in ((True, ARCH_V2_CORRECT), (False, ARCH_V2_SCRATCH)):
            net = TsrV2Net(correct, (24, 32), multi_scale=True)
            state = {"arch": arch, "route": "correct" if correct else "scratch", "model": net.state_dict()}
            restored = restore_v2(state)
            self.assertEqual(restored.arch(), arch)
            with tempfile.TemporaryDirectory() as tmp:
                out = Path(tmp) / "v2.mwnn"
                export_mwnn(state, out)
                raw = out.read_bytes()
                self.assertEqual(raw[:4], b"MWNN")
                ver, hlen = struct.unpack("<II", raw[4:12])
                self.assertEqual(ver, 1)
                self.assertGreater(hlen, 10)


if __name__ == "__main__":
    unittest.main()
