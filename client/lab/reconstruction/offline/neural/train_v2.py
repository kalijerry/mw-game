"""递归特征神经时域超分 V2 训练与蒸馏脚本。

特性：
- 自动适配 CUDA / MPS / CPU
- 混合精度（AMP）、线性预热 + 余弦学习率、EMA 滑动权重
- 多帧展开时域反传（携带 RGB 历史与 8 通道潜在状态）
- 复合损失：Charbonnier L1 + 像素风边缘损失 + 时域一致损失 + 高频细节损失
- 教师到学生知识蒸馏（兼容 V1 与 V2 教师检查点）
"""

import argparse
import copy
import math
from pathlib import Path
import random
import time

import torch
from torch.nn import functional as F

from data import clips, frames, load
from model import dilate
from model_v2 import TsrV2Net, _grid, _sample_scaled, count_v2
from pretrained import initialize_v2, load_model


def pick_device(choice):
    if choice != "auto":
        return torch.device(choice)
    if torch.cuda.is_available():
        return torch.device("cuda")
    if getattr(torch.backends, "mps", None) and torch.backends.mps.is_available():
        return torch.device("mps")
    return torch.device("cpu")


def pick_amp(device, choice):
    if choice == "off":
        return None
    if choice == "bf16":
        return torch.bfloat16
    if choice == "fp16":
        return torch.float16
    if device.type == "cuda":
        return torch.bfloat16 if torch.cuda.is_bf16_supported() else torch.float16
    if device.type == "mps":
        return None
    return torch.bfloat16


def _warp_on(image, motion):
    """设备无关的双线性运动补偿（兼容 CUDA / MPS / CPU）。"""
    h, w = image.shape[-2:]
    factor = h // motion.shape[-2]
    m = F.interpolate(motion, scale_factor=factor, mode="bilinear", align_corners=False) if factor > 1 else motion
    pts = _grid(h, w, device=image.device).to(m.dtype) + m * factor
    return _sample_scaled(image, pts, mode="bilinear")


def charbonnier(x, y, eps=1e-3):
    return torch.sqrt((x - y) ** 2 + eps * eps).mean()


def edges(x):
    return x[..., 1:, :] - x[..., :-1, :], x[..., :, 1:] - x[..., :, :-1]


def laplacian(x):
    padded = F.pad(x, (1, 1, 1, 1), mode="replicate")
    center = padded[..., 1:-1, 1:-1]
    nbrs = padded[..., :-2, 1:-1] + padded[..., 2:, 1:-1] + padded[..., 1:-1, :-2] + padded[..., 1:-1, 2:]
    return 4.0 * center - nbrs


class EMA:
    """带预热衰减的指数滑动平均权重。"""

    def __init__(self, model, decay=0.995):
        self.decay = decay
        self.shadow = {k: v.detach().float().clone() for k, v in model.state_dict().items()}

    @torch.no_grad()
    def update(self, model, step):
        d = min(self.decay, (1.0 + step) / (10.0 + step))
        for k, v in model.state_dict().items():
            self.shadow[k].mul_(d).add_(v.detach().float(), alpha=1.0 - d)

    def cpu_state(self):
        return {k: v.cpu() for k, v in self.shadow.items()}


def load_teacher(path, device):
    model = load_model(path)
    if isinstance(model, TsrV2Net):
        return model.to(device), True
    # V1 参考实现内置张量固定在 CPU，跨设备蒸馏时将其留在 CPU。
    return model, False


def move_batch(seq, device):
    nb = device.type == "cuda"
    return [{k: v.to(device, non_blocking=nb) for k, v in f.items()} for f in seq]


def sample_batch(data, size, crop, length, rng):
    parts = []
    for _ in range(size):
        seq = rng.choice(data)
        total, h, w = seq["depth"].shape[:3]
        start = rng.randrange(max(1, total - length + 1))
        ch, cw = min(crop, h), min(crop, w)
        top, left = rng.randrange(h - ch + 1), rng.randrange(w - cw + 1)
        idx = list(range(start, start + length))
        parts.append(frames(seq, idx, top, left, (ch, cw)))
    return [{k: torch.stack([p[k][t] for p in parts]) for k in parts[0]} for t in range(length)]


def composite_loss(model, seq, teacher=None, teacher_is_v2=False, kd_weight=0.5):
    """复合损失：Charbonnier L1 + 像素风边缘 + 时域一致 + 拉普拉斯高频细节 (+ 可选蒸馏)。"""
    history = depth = previous = None
    t_hist = t_depth = t_lat = None
    latent = None
    total = 0.0
    stats = {"l1": 0.0, "edge": 0.0, "temp": 0.0, "hf": 0.0, "kd": 0.0}
    for t, f in enumerate(seq):
        out, depth_now, latent = model(f, history, depth, latent)
        ref = f["reference"]
        l1 = charbonnier(out.float(), ref.float())
        edge = sum(charbonnier(a, b) for a, b in zip(edges(out.float()), edges(ref.float())))
        hf = charbonnier(laplacian(out.float()), laplacian(ref.float()))
        residual = out.float() - ref.float()
        step = l1 + 0.4 * edge + 0.15 * hf
        temp = torch.zeros((), device=out.device)
        if previous is not None:
            moved = _warp_on(previous + 0.5, dilate(f["motion"], f["depth"])) - 0.5
            temp = (residual - moved).abs().mean()
            step = step + 0.45 * temp
        kd = torch.zeros((), device=out.device)
        if teacher is not None:
            with torch.no_grad():
                if teacher_is_v2:
                    t_hist, t_depth, t_lat = teacher(f, t_hist, t_depth, t_lat)
                else:
                    tf = {k: v.detach().float().cpu() for k, v in f.items()}
                    t_hist, t_depth = teacher(tf, t_hist, t_depth)
            kd = charbonnier(out.float(), t_hist.to(out.device, dtype=torch.float32))
            step = step + kd_weight * kd
        w = 0.5 if t < 2 else 1.0
        total = total + step * w
        stats["l1"] += l1.item() * w
        stats["edge"] += edge.item() * w
        stats["temp"] += temp.item() * w
        stats["hf"] += hf.item() * w
        stats["kd"] += kd.item() * w
        history, depth, previous = out, depth_now, residual
    denom = max(1.0, sum(0.5 if t < 2 else 1.0 for t in range(len(seq))))
    return total / denom, {k: v / denom for k, v in stats.items()}


def build_lr_schedule(opt, total_steps, warmup_frac=0.05, min_ratio=0.02):
    warmup = max(1, int(total_steps * warmup_frac))

    def fn(step):
        if step < warmup:
            return (step + 1) / warmup
        progress = (step - warmup) / max(1, total_steps - warmup)
        cosine = 0.5 * (1.0 + math.cos(math.pi * min(1.0, progress)))
        return min_ratio + (1.0 - min_ratio) * cosine

    return torch.optim.lr_scheduler.LambdaLR(opt, fn)


def save_ckpt(path, model, ema, opt, sched, step, route, multi_scale):
    torch.save(
        {
            "arch": model.arch(),
            "route": route,
            "width": list(model.width),
            "multi_scale": multi_scale,
            "model": {k: v.detach().cpu() for k, v in model.state_dict().items()},
            "ema": ema.cpu_state(),
            "opt": opt.state_dict(),
            "schedule": sched.state_dict(),
            "step": step,
        },
        path,
    )


def main():
    p = argparse.ArgumentParser()
    p.add_argument("data")
    p.add_argument("out")
    p.add_argument("--route", choices=("scratch", "correct"), required=True)
    p.add_argument("--steps", type=int, default=4000)
    p.add_argument("--batch", type=int, default=4)
    p.add_argument("--crop", type=int, default=64)
    p.add_argument("--unroll", type=int, default=8)
    p.add_argument("--lr", type=float, default=2e-3)
    p.add_argument("--seed", type=int, default=4364)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--device", default="auto", choices=("auto", "cuda", "mps", "cpu"))
    p.add_argument("--amp", default="auto", choices=("auto", "off", "bf16", "fp16"))
    p.add_argument("--ema-decay", type=float, default=0.995)
    p.add_argument("--width", default="24,32")
    p.add_argument("--lite", action="store_true", help="单块轻量结构（每阶段 1 个门控残差块）")
    p.add_argument("--teacher", help="蒸馏教师检查点（兼容 V1 / V2）")
    p.add_argument("--kd-weight", type=float, default=0.5)
    p.add_argument("--log-every", type=int, default=100)
    start = p.add_mutually_exclusive_group()
    start.add_argument("--resume", help="继续完整训练检查点，包括优化器与步数")
    start.add_argument("--init", help="从同构 V2 的 .mwnn 或 .pt 权重开始新一轮微调")
    a = p.parse_args()
    if a.resume and Path(a.resume).suffix.lower() == ".mwnn":
        p.error("运行端权重没有训练状态，请用 --init")
    for source in (a.init, a.teacher):
        if source and Path(source).resolve() == Path(a.out).resolve():
            p.error("请将检查点输出到初始权重和教师文件以外的位置")

    device = pick_device(a.device)
    amp_dtype = pick_amp(device, a.amp)
    torch.set_num_threads(a.threads)
    torch.manual_seed(a.seed)
    rng = random.Random(a.seed)
    width = tuple(map(int, a.width.split(",")))
    multi_scale = not a.lite
    model = TsrV2Net(a.route == "correct", width, multi_scale=multi_scale).to(device)
    if a.init:
        initialize_v2(model, a.init)
    ema = EMA(model, decay=a.ema_decay)
    teacher, t_is_v2 = load_teacher(a.teacher, device) if a.teacher else (None, False)
    params = sum(x.numel() for x in model.parameters())
    macs = count_v2(model)
    print(f"设备={device} amp={amp_dtype} 架构={model.arch()} 宽度={width} 多尺度={multi_scale} "
          f"参数={params} MACs/输入像素={macs:.0f}", flush=True)

    opt = torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=1e-4)
    sched = build_lr_schedule(opt, a.steps)
    use_scaler = device.type == "cuda" and amp_dtype == torch.float16
    scaler = torch.amp.GradScaler("cuda", enabled=use_scaler)
    first = 0
    if a.resume:
        state = torch.load(a.resume, map_location="cpu", weights_only=True)
        model.load_state_dict(state["model"])
        if "ema" in state:
            ema.shadow = {k: v.to(device).float() for k, v in state["ema"].items()}
        opt.load_state_dict(state["opt"])
        sched.load_state_dict(state["schedule"])
        first = state["step"]

    data, known, since, acc, count = [], set(), time.time(), 0.0, 0
    for step in range(first, a.steps):
        if step == first or step % 500 == 0:
            for path in clips(a.data):
                if path not in known:
                    data.append(load(path))
                    known.add(path)
        seq = move_batch(sample_batch(data, a.batch, a.crop, a.unroll, rng), device)
        opt.zero_grad(set_to_none=True)
        if amp_dtype is not None and device.type in ("cuda", "cpu", "mps"):
            with torch.autocast(device.type, dtype=amp_dtype):
                loss, _ = composite_loss(model, seq, teacher, t_is_v2, a.kd_weight)
        else:
            loss, _ = composite_loss(model, seq, teacher, t_is_v2, a.kd_weight)
        if use_scaler:
            scaler.scale(loss).backward()
            scaler.unscale_(opt)
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            scaler.step(opt)
            scaler.update()
        else:
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            opt.step()
        sched.step()
        ema.update(model, step)
        if not torch.isfinite(loss):
            raise FloatingPointError(f"第 {step + 1} 步出现非有限损失：{loss.item()}")
        acc += loss.item()
        count += 1
        if (step + 1) % a.log_every == 0 or step == a.steps - 1:
            lr_now = sched.get_last_lr()[0]
            print(f"步 {step + 1}/{a.steps} 损失 {acc / count:.5f} lr {lr_now:.2e} "
                  f"段数 {len(data)} 用时 {time.time() - since:.1f}s", flush=True)
            acc, count = 0.0, 0
            save_ckpt(a.out, model, ema, opt, sched, step + 1, a.route, multi_scale)


if __name__ == "__main__":
    main()
