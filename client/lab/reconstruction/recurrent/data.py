"""把 v1 样本序列读进内存（半精度），按时间切小段并做镜像增广。"""

from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "offline"))
from dataset import clips  # noqa: E402


def load(root, split="train"):
    """每段返回一组张量，颜色已按各帧输入曝光映射到显示空间。"""
    result = []
    for clip in clips(Path(root), split):
        frames = [(clip.inputs(i), clip.target(i)) for i in range(len(clip.meta["frames"]))]
        exposure = np.array([f.info["exposure"] for f, _ in frames], np.float32)
        stack = lambda xs: torch.from_numpy(np.stack(xs).astype("f2"))
        chw = lambda xs: stack(xs).permute(0, 3, 1, 2).contiguous()
        result.append(
            dict(
                label=clip.label,
                path=clip.meta["path"],
                clip=clip,
                rgb=chw([f.rgb for f, _ in frames]),
                depth=stack([f.depth[None] for f, _ in frames]),
                motion=chw([f.motion for f, _ in frames]),
                reactive=stack([f.reactive[None] for f, _ in frames]),
                target=chw([t for _, t in frames]),
                jitter=torch.tensor([f.info["jitter"] for f, _ in frames], dtype=torch.float32),
                ratio=torch.from_numpy(exposure / np.concatenate([exposure[:1], exposure[:-1]])),
            )
        )
    return result


def batch(data, rng, count, length, crop):
    """返回按时间排列的帧列表。crop 为绘制网格边长。"""
    rows = []
    for _ in range(count):
        seq = data[int(rng.integers(len(data)))]
        n, _, h, w = seq["rgb"].shape
        t = int(rng.integers(n - length + 1))
        x, y = int(rng.integers(w - crop + 1)), int(rng.integers(h - crop + 1))
        flips = [d for d, on in ((3, rng.random() < 0.5), (2, rng.random() < 0.5)) if on]
        row = {}
        for key in ("rgb", "depth", "motion", "reactive", "target"):
            s = 2 if key == "target" else 1
            part = seq[key][t : t + length, :, s * y : s * (y + crop), s * x : s * (x + crop)]
            row[key] = part.float().flip(flips) if flips else part.float()
        sign = torch.tensor([-1.0 if 3 in flips else 1.0, -1.0 if 2 in flips else 1.0])
        # 裁剪后运动仍按整幅归一化，换算到小块。
        scale = torch.tensor([w / crop, h / crop])
        row["motion"] = row["motion"] * (sign * scale).view(1, 2, 1, 1)
        row["jitter"] = seq["jitter"][t : t + length] * sign
        row["ratio"] = seq["ratio"][t : t + length]
        rows.append(row)
    return [{k: torch.stack([r[k][i] for r in rows]) for k in rows[0]} for i in range(length)]
