"""训练、蒸馏与评分共用的权重输入。运行端文件只含网络参数。"""

import json
import math
from pathlib import Path
import struct

import numpy as np
import torch

from export_weights import ARCH
from model import restore as restore_v1
from model_v2 import ARCH_V2_CORRECT, ARCH_V2_SCRATCH, is_v2_state, restore_v2

LIMIT = 16 << 20  # 与运行端 Weights::parse 一致。
ROUTES = {name: route for route, name in ARCH.items()}
ROUTES.update({ARCH_V2_CORRECT: "correct", ARCH_V2_SCRATCH: "scratch"})


def _unique(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError(f"重复的头部字段：{key}")
        obj[key] = value
    return obj


def _read_mwnn(path):
    with path.open("rb") as f:
        raw = f.read(LIMIT + 1)
    if not 12 <= len(raw) <= LIMIT:
        raise ValueError("权重文件长度不符")
    magic, version, length = struct.unpack_from("<4sII", raw)
    pos = 12 + length
    if magic != b"MWNN" or version != 1 or pos > len(raw):
        raise ValueError("权重文件标识、版本或头部长度不符")
    meta = json.loads(raw[12:pos].decode("utf8"), object_pairs_hook=_unique)
    if not isinstance(meta, dict) or not isinstance(meta.get("tensors"), list):
        raise ValueError("权重文件缺少张量表")
    arch = meta.get("arch")
    if not isinstance(arch, str) or arch not in ROUTES:
        raise ValueError("未识别的权重架构")

    tensors = {}
    for item in meta["tensors"]:
        if not isinstance(item, dict):
            raise ValueError("张量描述不完整")
        name, shape = item.get("name"), item.get("shape")
        if not isinstance(name, str) or not name or name in tensors:
            raise ValueError("缺少张量名称或名称重复")
        if not (
            isinstance(shape, list)
            and len(shape) in (1, 4)
            and all(type(n) is int and n > 0 for n in shape)
        ):
            raise ValueError(f"张量形状无效：{name}")
        size = math.prod(shape)
        if pos + 4 * size > len(raw):
            raise ValueError(f"张量数据不完整：{name}")
        values = np.frombuffer(raw, dtype="<f4", count=size, offset=pos)
        if not np.isfinite(values).all():
            raise ValueError(f"权重含非有限值：{name}")
        tensors[name] = torch.from_numpy(values.astype(np.float32).reshape(shape))
        pos += 4 * size
    if pos != len(raw):
        raise ValueError("权重文件尾部有多余数据")

    # 按运行端限制检查宽度，再按形状建网，避免由错误文件触发大规模分配。
    if arch in (ARCH_V2_CORRECT, ARCH_V2_SCRATCH):
        limits = {"stem.weight": 24, "enc2_proj.weight": 32}
    else:
        limits = {f"{layer}.0.0.weight": 64 for layer in ("first", "second", "third")}
    for name, limit in limits.items():
        weight = tensors.get(name)
        if weight is None or weight.ndim != 4 or weight.shape[0] % 4 or weight.shape[0] > limit:
            raise ValueError(f"运行端不支持该通道宽度：{name}")
    return {"arch": arch, "route": ROUTES[arch], "model": tensors}


def _read(path):
    path = Path(path)
    if path.suffix.lower() == ".mwnn":
        return _read_mwnn(path)
    state = torch.load(path, map_location="cpu", weights_only=True)
    if not isinstance(state, dict) or "model" not in state:
        raise ValueError("缺少模型参数")
    # 早期 V1 检查点只保存 route。
    route = state.get("route")
    arch = state.get("arch") or (ARCH.get(route) if isinstance(route, str) else None)
    if not isinstance(arch, str) or arch not in ROUTES or state.get("route", ROUTES[arch]) != ROUTES[arch]:
        raise ValueError("检查点的架构或路线不符")
    state["route"] = ROUTES[arch]
    weights = state.get("ema") if is_v2_state(state) else None
    if weights is None:
        weights = state["model"]
    if not isinstance(weights, dict) or not weights:
        raise ValueError("检查点缺少张量表")
    for name, value in weights.items():
        if not isinstance(value, torch.Tensor) or not value.is_floating_point() or not torch.isfinite(value).all():
            raise ValueError(f"检查点参数无效：{name}")
    return state


def load_model(path):
    """按权重的架构严格装载教师或评分模型，V2 优先使用 EMA。"""
    state = _read(path)
    try:
        return restore_v2(state) if is_v2_state(state) else restore_v1(state)
    except (KeyError, RuntimeError, IndexError) as exc:
        raise ValueError(f"权重与所声明的网络不匹配：{exc}") from exc


def initialize_v2(model, path):
    """只迁移同构 V2 的网络参数。宽度或层数不同的网络应改用蒸馏。"""
    state = _read(path)
    if state.get("arch") != model.arch():
        raise ValueError("--init 需要相同路线的 V2 权重，跨架构请用 --teacher")
    weights = state.get("ema") or state["model"]
    expected = model.state_dict()
    if weights.keys() != expected.keys() or any(weights[n].shape != v.shape for n, v in expected.items()):
        raise ValueError("--init 权重与目标网络不匹配，请核对 --width 与 --lite 或改用 --teacher")
    model.load_state_dict(weights, strict=True)
