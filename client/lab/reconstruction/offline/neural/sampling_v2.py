"""设备无关的 2D 重投影采样（双线性与三次卷积 a=-0.75，完整支持 CUDA / MPS / CPU 反向传播）。"""

import torch
from torch.nn import functional as F


def _cubic_weight(x):
    a = -0.75
    t = x.abs()
    w1 = ((a + 2.0) * t - (a + 3.0)) * t * t + 1.0
    w2 = ((a * t - 5.0 * a) * t + 8.0 * a) * t - 4.0 * a
    return torch.where(t <= 1.0, w1, torch.where(t < 2.0, w2, torch.zeros_like(t)))


def _bilinear_gather(image, points):
    """纯张量双线性采样（兼容 MPS 前向与反向传播）。"""
    n, c, h, w = image.shape
    at = points - 0.5
    bx = torch.floor(at[:, 0]).clamp(0, w - 1)
    by = torch.floor(at[:, 1]).clamp(0, h - 1)
    fx = (at[:, 0] - bx).clamp(0.0, 1.0).unsqueeze(1)
    fy = (at[:, 1] - by).clamp(0.0, 1.0).unsqueeze(1)
    x0 = bx.long()
    y0 = by.long()
    x1 = (x0 + 1).clamp(0, w - 1)
    y1 = (y0 + 1).clamp(0, h - 1)
    flat = image.view(n, c, h * w)
    pick = lambda yy, xx: flat.gather(2, (yy * w + xx).view(n, 1, -1).expand(-1, c, -1)).view(
        n, c, points.shape[2], points.shape[3]
    )
    top = pick(y0, x0) * (1.0 - fx) + pick(y0, x1) * fx
    bot = pick(y1, x0) * (1.0 - fx) + pick(y1, x1) * fx
    return top * (1.0 - fy) + bot * fy


def _bicubic_gather(image, points):
    """纯张量 4×4 三次卷积插值（a=-0.75，与 WGSL `warp_history` 一致，兼容 MPS 前反向）。"""
    n, c, h, w = image.shape
    at = points - 0.5
    base = torch.floor(at)
    frac = at - base
    bx = base[:, 0].long()
    by = base[:, 1].long()
    fx = frac[:, 0]
    fy = frac[:, 1]
    out = torch.zeros(n, c, points.shape[2], points.shape[3], dtype=image.dtype, device=image.device)
    flat = image.view(n, c, h * w)
    for dy in (-1, 0, 1, 2):
        wy = _cubic_weight(dy - fy).unsqueeze(1)
        py = (by + dy).clamp(0, h - 1) * w
        for dx in (-1, 0, 1, 2):
            wx = _cubic_weight(dx - fx).unsqueeze(1)
            px = (bx + dx).clamp(0, w - 1)
            idx = (py + px).view(n, 1, -1).expand(-1, c, -1)
            sampled = flat.gather(2, idx).view(n, c, points.shape[2], points.shape[3])
            out = out + sampled * (wx * wy)
    return out


def sample_scaled(image, points, mode="bilinear"):
    """按任意 `(w, h)` 像素中心坐标采样（出界取边缘），与 WGSL 一致。"""
    if image.device.type == "mps":
        return _bicubic_gather(image, points) if mode == "bicubic" else _bilinear_gather(image, points)
    h, w = image.shape[-2:]
    scale = torch.tensor([2.0 / w, 2.0 / h], dtype=points.dtype, device=points.device).view(1, 2, 1, 1)
    grid = (points * scale - 1.0).permute(0, 2, 3, 1)
    return F.grid_sample(image, grid, mode=mode, padding_mode="border", align_corners=False)
