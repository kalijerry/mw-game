"""为 parity_v2.rs 生成合成序列与 Python V2 参考输出（支持 correct / scratch、std / lite）。

用法：parity_v2.py neural代码目录 新输出目录 [correct|scratch] [std|lite] [宽 高 帧数]
"""

import json
import sys
from pathlib import Path

import numpy as np
import torch


def main(code, out, route="correct", tier="std", w=64, h=48, frames=4):
    sys.path.insert(0, code)
    from export_weights import write as export_mwnn
    from model_v2 import TsrV2Net

    correct = route == "correct"
    width = (24, 32) if tier == "std" else (16, 24)
    multi_scale = tier == "std"
    torch.manual_seed(4364)
    net = TsrV2Net(correct, width, multi_scale=multi_scale).eval()

    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    export_mwnn({"arch": net.arch(), "route": route, "model": net.state_dict()}, out / "model.mwnn")

    rng = np.random.default_rng(17)
    near, far, light = 0.1, 500.0, 0.75
    blocks = lambda c, s: np.kron(rng.random((h // s + 1, w // s + 1, c)), np.ones((s, s, 1)))[:h, :w]
    base, distance = blocks(3, 6) * 2.0, 2.0 + blocks(1, 9) * 30.0
    history = previous = latent = None
    records = []
    for i in range(frames):
        dpath = out / f"{i:04d}"
        dpath.mkdir()
        color = (np.roll(base, (i, 2 * i), (0, 1)) + rng.random((h, w, 3)) * 0.1).astype("<f2")
        metres = np.roll(distance, (i, 2 * i), (0, 1))[..., 0]
        raw = (far * (metres - near) / (metres * (far - near))).astype("<f4")
        motion = (np.array([-2.0, -1.0]) + blocks(2, 7) * 0.6 - 0.3) / (w, h)
        motion = motion.astype("<f2")
        reactive = (blocks(1, 11)[..., 0] > 0.8).astype("u1") * 255
        big = np.repeat(np.repeat(color.astype("<f4"), 2, 0), 2, 1)
        general = (big + rng.random(big.shape) * 0.05).astype("<f2")
        jitter = (rng.random(2) - 0.5).astype("<f4")
        alpha = lambda a: np.concatenate([a, np.ones((*a.shape[:2], 1), "<f2")], 2).astype("<f2")
        alpha(color).tofile(dpath / "color.rgba16f")
        alpha(general).tofile(dpath / "general.rgba16f")
        raw.tofile(dpath / "depth.f32")
        motion.tofile(dpath / "motion.rg16f")
        reactive.tofile(dpath / "reactive.r8")

        def shown(a):
            x = torch.from_numpy(a.astype("<f4")).clamp(min=0) * light
            return ((x / (1 + x)) ** (1 / 2.2)).permute(2, 0, 1)[None]

        d = torch.from_numpy(raw.copy())[None, None]
        f = {
            "color": shown(color),
            "depth": near * far / (far - d * (far - near)),
            "motion": torch.from_numpy(motion.astype("<f4")).permute(2, 0, 1)[None]
            * torch.tensor([w, h], dtype=torch.float32).view(1, 2, 1, 1),
            "reactive": torch.from_numpy(reactive.astype("<f4") / 255)[None, None],
            "general": shown(general),
            "jitter": torch.from_numpy(jitter.copy())[None],
        }
        with torch.no_grad():
            history, previous, latent = net(f, history, previous, latent)
        history[0].permute(1, 2, 0).numpy().astype("<f4").tofile(dpath / "expect.f32")
        records.append({"jitter": jitter.tolist(), "reset": i == 0})
    meta = {
        "render": [w, h],
        "near": near,
        "far": far,
        "exposure": light,
        "route": route,
        "tier": tier,
        "frames": records,
    }
    (out / "manifest.json").write_text(json.dumps(meta))


if __name__ == "__main__":
    args = sys.argv[1:]
    main(args[0], args[1], *(args[2:4]), *map(int, args[4:7]))
