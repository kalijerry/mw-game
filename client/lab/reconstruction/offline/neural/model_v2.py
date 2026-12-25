"""自研递归特征神经时域超分 V2（`mw-neural-tsr-v2`）。

结构：
- 1/2 渲染分辨率轻量门控多尺度深度可分离 U 形骨干（宽度 `(b, c)`：standard `(24, 32)` 双块多尺度 `d=1,2`，
  lite `(16, 24)` 单块 `d=1`）。
- 递归紧凑 8 通道半精度时域潜在状态（1/2 渲染分辨率，门控更新）。
- 逐像素渲染分辨率输出头（双线性采样骨干特征 + 本像素精确历史差/遮挡/反应/运动/通用差）。
- 双模式：`scratch`（独立无通用超分依赖）与 `correct`（含通用结果输入与候选）。
- 4K（1920×1080 → 3840×2160）逻辑显存：correct std 205.66 MiB、lite 189.84 MiB，
  scratch std 142.38 MiB、lite 126.56 MiB（全部 <= 220 MiB）。
"""

import torch
from torch import nn
from torch.nn import functional as F

from model import _grid, _shuffle, blend, dilate
from sampling_v2 import sample_scaled as _sample_scaled

LATENT_CHANNELS = 8
HEAD_LOCAL_BASE = 15
ARCH_V2_CORRECT = "mw-neural-tsr-v2-correct"
ARCH_V2_SCRATCH = "mw-neural-tsr-v2-scratch"


class GatedResBlock(nn.Module):
    """轻量门控深度可分离残差块：DW3x3(dilation) -> PW1x1(C -> 2C) -> x + LeakyReLU(u) * sigmoid(v)。"""

    def __init__(self, channels, dilation=1):
        super().__init__()
        self.dilation = dilation
        self.dw = nn.Conv2d(channels, channels, 3, padding=dilation, dilation=dilation, groups=channels)
        self.pw = nn.Conv2d(channels, 2 * channels, 1)

    def forward(self, x):
        u, v = self.pw(self.dw(x)).chunk(2, dim=1)
        return x + F.leaky_relu(u, 0.1) * torch.sigmoid(v.clamp(-20.0, 20.0))


def _stage(channels, multi_scale):
    if multi_scale:
        return nn.ModuleList([GatedResBlock(channels, 1), GatedResBlock(channels, 2)])
    return nn.ModuleList([GatedResBlock(channels, 1)])


def _run_stage(stage, x):
    for block in stage:
        x = block(x)
    return x


def _taps_on(color, jitter):
    """设备无关的 3×3 样本与子像素距离平方计算（兼容 CUDA / MPS / CPU）。"""
    n, _, h, w = color.shape
    near = F.unfold(F.pad(color, (1, 1, 1, 1), "replicate"), 3).view(n, 3, 9, h, w)
    offsets = torch.tensor(
        [[x, y] for y in (-1, 0, 1) for x in (-1, 0, 1)], dtype=color.dtype, device=color.device
    )
    centers = torch.tensor(
        [[-0.25, -0.25], [0.25, -0.25], [-0.25, 0.25], [0.25, 0.25]],
        dtype=color.dtype,
        device=color.device,
    )
    at = offsets[None, None] - jitter[:, None, None]
    distance = ((at - centers[None, :, None]) ** 2).sum(-1)
    return near, distance[..., None, None].expand(-1, -1, -1, h, w)


def _warp_history(history, motion):
    h, w = history.shape[-2:]
    factor = h // motion.shape[-2]
    m = F.interpolate(motion, scale_factor=factor, mode="bilinear", align_corners=False)
    pts = _grid(h, w, device=history.device).to(m.dtype) + m * factor
    return _sample_scaled(history, pts, mode="bicubic").clamp(0.0, 1.0)


class TsrV2Net(nn.Module):
    """半分辨率门控多尺度骨干 + 递归 8 通道潜在状态 + 逐像素输出头。"""

    BASE = 21

    def __init__(self, correct, width=(24, 32), multi_scale=True):
        super().__init__()
        self.correct = bool(correct)
        self.width = tuple(width)
        self.multi_scale = bool(multi_scale)
        b, c = self.width
        stem_in = self.BASE + (12 if self.correct else 0) + LATENT_CHANNELS
        head_in = b + HEAD_LOCAL_BASE + (12 if self.correct else 0)
        self.kinds = 3 if self.correct else 2

        self.stem = nn.Conv2d(stem_in, b, 1)
        self.enc1 = _stage(b, self.multi_scale)
        self.enc2_proj = nn.Conv2d(b, c, 1)
        self.enc2 = _stage(c, self.multi_scale)
        self.merge2 = nn.Conv2d(b + c, b, 1)
        self.dec2 = _stage(b, False)
        self.latent = nn.Conv2d(b + LATENT_CHANNELS, 2 * LATENT_CHANNELS, 1)
        self.head = nn.Conv2d(head_in, 36 + 4 * self.kinds, 1)

        with torch.no_grad():
            self.head.weight.mul_(0.1)
            self.head.bias.zero_()
            bias = self.head.bias[36:].view(self.kinds, 4)
            bias[0] = 2.0
            if self.correct:
                bias[2] = 2.0
            self.latent.weight.mul_(0.1)
            self.latent.bias.zero_()
            self.latent.bias[LATENT_CHANNELS:] = -1.5

    def arch(self):
        return ARCH_V2_CORRECT if self.correct else ARCH_V2_SCRATCH

    def forward(self, f, history, previous_depth, latent=None):
        """执行单帧前向。返回 `(output_rgb, current_depth, next_latent)`。"""
        color, depth = f["color"], f["depth"]
        motion = dilate(f["motion"], depth)
        jitter = f["jitter"]
        values, distance = _taps_on(color, jitter)
        prior = -2.5 * distance
        spatial = _shuffle(blend(values, prior.softmax(2)))
        n, _, h, w = depth.shape
        h1, w1 = h // 2, w // 2
        if history is None:
            warped = spatial
            gone = torch.ones_like(depth)
        else:
            warped = _warp_history(history, motion)
            pts0 = _grid(h, w, device=color.device).to(motion.dtype) + motion
            before = _sample_scaled(previous_depth, pts0, mode="bilinear")
            gone = ((depth - before).abs() / depth.clamp(min=1e-3) * 10.0).clamp(0.0, 1.0)

        diff = (F.pixel_unshuffle(warped, 2) - color.repeat_interleave(4, 1)) * 4.0
        motion_mag = (motion.norm(dim=1, keepdim=True) / 4.0).clamp(0.0, 1.0)
        inside = [
            color,
            diff,
            depth.clamp(min=0.05).log() / 6.0,
            gone,
            f["reactive"],
            motion_mag,
            jitter.view(n, 2, 1, 1).expand(-1, -1, h, w),
        ]
        gen_diff = None
        if self.correct:
            general = F.pixel_unshuffle(f["general"], 2)
            gen_diff = (general - color.repeat_interleave(4, 1)) * 4.0
            inside.append(gen_diff)
        base_half = F.avg_pool2d(torch.cat(inside, 1), 2)

        if history is None or latent is None:
            prev_l = torch.zeros(n, LATENT_CHANNELS, h1, w1, dtype=base_half.dtype, device=base_half.device)
        else:
            m_half = F.avg_pool2d(motion, 2) * torch.tensor(
                [w1 / w, h1 / h], dtype=motion.dtype, device=motion.device
            ).view(1, 2, 1, 1)
            pts1 = _grid(h1, w1, device=base_half.device).to(m_half.dtype) + m_half
            prev_l = _sample_scaled(latent, pts1, mode="bilinear")

        x = F.leaky_relu(self.stem(torch.cat([base_half, prev_l], 1)), 0.1)
        x1 = _run_stage(self.enc1, x)
        x2 = F.leaky_relu(self.enc2_proj(F.avg_pool2d(x1, 2)), 0.1)
        x2 = _run_stage(self.enc2, x2)
        up = lambda t, like: F.interpolate(t, size=like.shape[-2:], mode="nearest")
        y2 = F.leaky_relu(self.merge2(torch.cat([x1, up(x2, x1)], 1)), 0.1)
        y2 = _run_stage(self.dec2, y2)

        lu = self.latent(torch.cat([y2, prev_l], 1)).float()
        cand = torch.tanh(lu[:, :LATENT_CHANNELS].clamp(-10.0, 10.0))
        gate = torch.sigmoid(lu[:, LATENT_CHANNELS:].clamp(-20.0, 20.0))
        next_latent = (prev_l.float() * (1.0 - gate) + cand * gate).to(y2.dtype)

        pts_bb = (
            _grid(h, w, device=y2.device).to(y2.dtype)
            * torch.tensor([w1 / w, h1 / h], dtype=y2.dtype, device=y2.device).view(1, 2, 1, 1)
        ).expand(n, -1, -1, -1)
        bb_full = _sample_scaled(y2, pts_bb, mode="bilinear")
        head_parts = [bb_full, diff, gone, f["reactive"], motion_mag]
        if self.correct:
            head_parts.append(gen_diff)
        out = self.head(torch.cat(head_parts, 1)).float()
        kernel = (out[:, :36].view(n, 4, 9, h, w) + prior).softmax(2)
        current = _shuffle(blend(values, kernel))
        weights = out[:, 36:].view(n, self.kinds, 4, h, w)
        if history is None:
            weights = torch.cat([weights[:, :1] - 20.0, weights[:, 1:]], 1)
        weights = weights.softmax(1)
        candidates = [warped, current] + ([f["general"]] if self.correct else [])
        result = sum(c * F.pixel_shuffle(weights[:, i], 2) for i, c in enumerate(candidates))
        return result, depth, next_latent


def is_v2_state(state):
    return state.get("arch", "") in (ARCH_V2_CORRECT, ARCH_V2_SCRATCH)


def restore_v2(state):
    """从检查点重建 V2 网络（优先使用 EMA 权重）。"""
    weights = state.get("ema") or state["model"]
    b = weights["stem.weight"].shape[0]
    c = weights["enc2_proj.weight"].shape[0]
    multi_scale = "enc1.1.dw.weight" in weights
    correct = state["arch"] == ARCH_V2_CORRECT
    net = TsrV2Net(correct, (b, c), multi_scale=multi_scale)
    net.load_state_dict(weights)
    return net.eval()


def count_v2(model, h=64, w=64):
    """统计 V2 所有卷积每输入像素乘加次数（MACs/input-px）。"""
    total = []

    def hook(m, _, o):
        total.append(m.weight.numel() * o.shape[-1] * o.shape[-2])

    handles = [m.register_forward_hook(hook) for m in model.modules() if isinstance(m, nn.Conv2d)]
    dev = next(model.parameters()).device
    f = {
        "color": torch.zeros(1, 3, h, w, device=dev),
        "depth": torch.ones(1, 1, h, w, device=dev),
        "motion": torch.zeros(1, 2, h, w, device=dev),
        "reactive": torch.zeros(1, 1, h, w, device=dev),
        "general": torch.zeros(1, 3, 2 * h, 2 * w, device=dev),
        "jitter": torch.zeros(1, 2, device=dev),
    }
    with torch.no_grad():
        model(f, None, None, None)
    for x in handles:
        x.remove()
    return sum(total) / (h * w)


def estimate_v2_vram_mib(width, correct, render=(1920, 1080)):
    """与 Rust `estimate_v2_memory` 完全一致的逻辑显存估算（MiB）。"""
    rw, rh = render
    levels = [(rw, rh), (max(1, rw // 2), max(1, rh // 2)), (max(1, rw // 4), max(1, rh // 4))]
    px = lambda l: levels[l][0] * levels[l][1]
    feat = lambda l, ch: px(l) * ch * 2
    b, c = width
    out_px = rw * 2 * rh * 2
    history = out_px * 4 * 2
    general = out_px * 8 if correct else 0
    latent = px(1) * LATENT_CHANNELS * 2 * 2
    guides = px(0) * 4 * 2
    arena_single = max(feat(1, b), feat(2, c))
    return (history + general + latent + guides + arena_single * 2) / (1024 * 1024)
