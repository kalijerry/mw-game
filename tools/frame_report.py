"""读取帧阶段基准的报告和截图清单，口径见 client/desktop/src/frame_bench/。"""

import math
import re
from dataclasses import dataclass
from pathlib import Path
from struct import pack, unpack

SCENES = ("still-idle", "turn-moving", "walk-moving", "edit-idle",
          "walk-debug", "still-inventory", "walk-inventory")
PHASES = ("准备合计", "剔除", "排序", "批计划", "写缓冲", "场景合计", "界面布局",
          "界面网格化", "界面上传", "界面记录", "界面合计", "全部", "整帧含显卡")
UPLOAD = "区块重传"
COLUMNS = "| 阶段 | P50 | ± | P99 | ± | 最大 |"
RULE = "|---|---:|---:|---:|---:|---:|"
UNITS = "数字是各轮分位数的中位数，± 是各轮极差的一半，单位微秒。"


@dataclass
class Scene:
    stats: str
    times: dict[str, str]
    uploads: int | None


@dataclass
class Report:
    header: str
    size: tuple[int, int]
    frames: int
    rounds: int
    scenes: dict[str, Scene]


def f32(value):
    return unpack("f", pack("f", float(value)))[0]


def resolution(header):
    match = re.fullmatch(r"- 显卡：.+（.+），界面 ([\d.]+)×([\d.]+)，像素比 ([\d.]+)，相机 \[(.+)\]", header)
    if not match:
        raise ValueError("显卡、界面或相机信息异常")
    eye = match[4].split(",")
    if len(eye) != 3 or not all(math.isfinite(f32(v)) for v in eye):
        raise ValueError("相机坐标异常")
    # 与离屏目标一致，先按单精度乘像素比，再截断到整数。
    width, height, ratio = map(f32, match.groups()[:3])
    size = int(f32(width * ratio)), int(f32(height * ratio))
    if min(size) <= 0:
        raise ValueError("画面尺寸异常")
    return size


def read_scene(lines, total):
    name, *body = lines
    if (len(body) < 3 or not re.fullmatch(r"可见区块 \d+，绘制调用 \d+，缓冲页 \d+", body[0])
            or body[1:3] != [COLUMNS, RULE]):
        raise ValueError(f"{name} 缺少场景统计或分位数表头异常")
    phases = set(PHASES)
    uploads = None
    if name == "edit-idle":
        sample = re.fullmatch(r"区块重传样本 (\d+) / (\d+)，只统计发生重传的帧和轮次，未计入“全部”。", body.pop())
        if not sample or int(sample[2]) != total or int(sample[1]) > total:
            raise ValueError(f"{name} 区块重传样本异常")
        uploads = int(sample[1])
        if uploads:
            phases.add(UPLOAD)
    times = {}
    for row in body[3:]:
        parts = [cell.strip() for cell in row.split("|")]
        if (len(parts) != 8 or parts[0] or parts[-1] or parts[1] not in phases
                or not all(re.fullmatch(r"\d+\.\d", n) for n in parts[2:-1])):
            raise ValueError(f"{name} 阶段重复、未知或数据异常：{row}")
        _, phase, p50, e50, p99, e99, peak, _ = parts
        if not float(p50) <= float(p99) <= float(peak) or not all(
                math.isfinite(float(v)) for v in parts[2:-1]):
            raise ValueError(f"{name} {phase} 分位数异常")
        times[phase] = f"{p50}±{e50} / {p99}±{e99} / {peak}"
        phases.remove(phase)
    if phases:
        raise ValueError(f"{name} 缺少阶段 {sorted(phases)}")
    return Scene(body[0], times, uploads)


def read_report(folder: Path):
    sections = (folder / "frame-bench.md").read_text(encoding="utf-8").split("\n## ")
    head = [line for line in sections[0].splitlines() if line]
    if len(head) != 3 or head[0] != "# 帧阶段基准":
        raise ValueError("帧阶段报告头异常")
    size = resolution(head[1])
    counts = re.fullmatch(r"- 每轮 ([1-9]\d*) 帧，共 ([1-9]\d*) 轮。" + UNITS, head[2])
    if not counts:
        raise ValueError("帧数、轮数或计时单位异常")
    frames, rounds = map(int, counts.groups())
    scenes = {}
    for section in sections[1:]:
        lines = [line for line in section.splitlines() if line]
        if not lines or lines[0] not in SCENES or lines[0] in scenes:
            raise ValueError(f"未知或重复场景 {lines[:1]}")
        scenes[lines[0]] = read_scene(lines, frames * rounds)
    if missing := set(SCENES) - scenes.keys():
        raise ValueError(f"缺少场景 {sorted(missing)}")
    return Report(head[1], size, frames, rounds, scenes)


def check_pair(before, after):
    if before.header != after.header:
        raise ValueError(f"显卡、后端、界面、像素比或相机不符\n{before.header}\n{after.header}")
    if (before.frames, before.rounds) != (after.frames, after.rounds):
        raise ValueError("每轮帧数或轮数不符")
    counts = [r.scenes["edit-idle"].uploads for r in (before, after)]
    if counts[0] != counts[1]:
        raise ValueError(f"区块重传样本数不符 {counts[0]} → {counts[1]}")


def samples(folder, frames, sequences):
    """逐目录核对。即便两边漏了同一张也要报错，短轮次的同名截图只算一次。"""
    shots = {p.name for p in folder.iterdir() if p.suffix.lower() == ".png"}
    result = {}
    for name in SCENES:
        if name in sequences:
            indices = range(frames)
        else:
            indices = sorted({0, frames // 2, frames - 1})
        for i in indices:
            file = f"{name}-{i}.png"
            if file not in shots:
                raise ValueError(f"缺少 {file}")
            shots.remove(file)
        result[name] = indices
    if shots:
        raise ValueError(f"非预期截图 {min(shots)}，请核对场景和帧号")
    return result
