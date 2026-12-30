#!/usr/bin/env python3
"""逐像素对照两份 --frame-bench 输出（需 Pillow、numpy）。

python3 -B tools/compare_frames.py 旧目录 新目录
每组默认检查首、中、末帧。可用 MW_BENCH_FRAMES=3 取得帧号相邻的三张图。
如另有同轨迹完整序列，用 --sequence walk-moving，按原名提供该组从 0 到末帧的全部图。
核对实际画质档位、视距、世界来源与驱动。旧报告的缺失字段显示为未知，需另行确认。
世界来源只记来源类别或默认种子，存档副本需要另行核对。旧、新、旧复测时分别用两份旧版对照。
退出码 0 表示所查像素相同，1 表示有差异，2 表示输入异常或不可比。
"""

import argparse
import struct
import sys
from pathlib import Path

from frame_report import SCENES, UPLOAD, check_pair, read_report, samples

TILE = 16


def pixels(path, size):
    """只接受基准使用的单张 8 位 RGBA，避免解码降位后误判相等。"""
    from PIL import Image
    import numpy as np

    try:
        with path.open("rb") as stream:
            header = stream.read(26)
            if header[24:26] != b"\x08\x06":
                raise ValueError("需要 8 位 RGBA 截图")
            end_chunk = stream.seek(-12, 2)
            if stream.read() != b"\0\0\0\0IEND\xaeB\x60\x82":
                raise ValueError("文件末尾异常")
            with Image.open(stream, formats=["PNG"]) as image:
                if image.size != size or image.is_animated:
                    raise ValueError(f"需要单张 {size}，实际 {image.size}")
                image.verify()
                # 校验停在首个结束块，可能尚未读取它的 4 字节校验和。
                if stream.tell() not in (end_chunk + 8, end_chunk + 12):
                    raise ValueError("首张图后仍有数据")
            with Image.open(stream, formats=["PNG"]) as image:
                return np.asarray(image)
    except (OSError, EOFError, ValueError, SyntaxError, struct.error, Image.DecompressionBombError) as err:
        raise ValueError(f"{path} 无法核对截图：{err}") from err


def peak(values):
    """返回绝对峰值及首个位置，不按全图面积稀释孤立坏点。"""
    y, x = divmod(int(values.argmax()), values.shape[1])
    return int(values[y, x]), (x, y)


def magnitude(delta, axis=None):
    """逐通道合并绝对差，求边时只需单通道的临时数组。"""
    import numpy as np

    result = None
    for channel in np.moveaxis(delta, 2, 0):
        if axis is None:
            values = np.abs(channel)
        else:
            values = np.diff(channel, axis=axis)
            np.abs(values, out=values)
        if result is None:
            result = values
        else:
            np.maximum(result, values, out=result)
    return result


def region(delta):
    import numpy as np

    strength = magnitude(delta)
    value, pos = peak(strength)
    # 各块按差值总量排序。最后一行或一列只统计图内像素。
    totals = np.add.reduceat(strength, range(0, strength.shape[0], TILE), axis=0)
    totals = np.add.reduceat(totals, range(0, strength.shape[1], TILE), axis=1)
    _, (col, row) = peak(totals)
    x, y = col * TILE, row * TILE
    patch = strength[y:y + TILE, x:x + TILE]
    return (f"变化 {np.count_nonzero(strength)} 像素，峰值 {value} 在 {pos}，"
            f"差值总量最大块 {(x, y)} 改变 {np.count_nonzero(patch)}/{patch.size}")


def edges(delta):
    """对有符号差值求相邻差分，等于两版对应边的梯度之差。"""
    import numpy as np

    result = []
    for axis, direction in ((1, "右"), (0, "下")):
        if delta.shape[axis] > 1:
            gradient = magnitude(delta, axis)
            value, pos = peak(gradient)
            if value:
                result.append(f"向{direction} {np.count_nonzero(gradient)} 条，峰值 {value} 在 {pos}")
    return "，".join(result) or "无"


def difference(old, new, file, size):
    import numpy as np

    a, b = pixels(old / file, size), pixels(new / file, size)
    if np.array_equal(a, b):
        return None
    return np.subtract(b, a, dtype=np.int16)


def temporal_region(previous, current):
    """只比较两版帧间变化的差。保留符号，正负反转时峰值可达 510。"""
    if previous is None:
        return region(current) if current is not None else None
    if current is not None:
        # 后续只用绝对值。复用即将丢弃的上一帧，避免再分配整张图。
        previous -= current
    return region(previous) if previous.any() else None


def compare_scene(old, new, name, indices, size):
    changed = adjacent = 0
    previous = None
    for index, i in enumerate(indices):
        file = f"{name}-{i}.png"
        delta = difference(old, new, file, size)
        if delta is not None:
            changed += 1
            print(f"  {file} {region(delta)}。轮廓差分：{edges(delta)}")
        if index and i == indices[index - 1] + 1:
            adjacent += 1
            if motion := temporal_region(previous, delta):
                print(f"  时序变化 {name} {i - 1}→{i}：{motion}")
        previous = delta if index + 1 < len(indices) and indices[index + 1] == i + 1 else None
        del delta
    span = f"0…{indices[-1]}" if isinstance(indices, range) else "、".join(map(str, indices))
    print(f"  帧号 {span}，对照 {len(indices)} 张，差异 {changed} 张，时序检查 {adjacent} 对相邻帧")
    return changed


def inputs(folder, sequences):
    try:
        report = read_report(folder)
        return report, samples(folder, report.frames, sequences)
    except (OSError, ValueError, OverflowError) as err:
        raise ValueError(f"{folder}：{err}") from err


def compare(old, new, sequences, all_phases):
    before, groups = inputs(old, sequences)
    after, _ = inputs(new, sequences)
    metadata = check_pair(before, after)
    print(before.header)
    print("运行元数据（旧 → 新）")
    print("\n".join(metadata))
    print(f"每轮 {before.frames} 帧，共 {before.rounds} 轮。微秒，旧 → 新，P50±半极差 / P99±半极差 / 最大")
    print("“全部”为主线程计时，“整帧含显卡”为墙钟计时。区块重传另列。")
    print(f"坐标从左上角 (0, 0) 起。取四通道最大绝对差，按 {TILE}×{TILE} 分块。")
    print("截图为计时后补画，帧号不相邻时不作时序检查。差异只供定位，需另看实玩运动和帧间隔。")
    changed = 0
    for name, indices in groups.items():
        a, b = before.scenes[name], after.scenes[name]
        print(f"\n{name}  {a.stats}" + (f" → {b.stats}" if a.stats != b.stats else ""))
        if a.uploads is not None:
            print(f"  区块重传样本 {a.uploads} / {before.frames * before.rounds}")
        for phase, timing in a.times.items():
            if all_phases or phase in ("全部", "整帧含显卡", UPLOAD):
                print(f"  {phase}  {timing} → {b.times[phase]}")
        changed += compare_scene(old, new, name, indices, before.size)
    print(f"\n共对照 {sum(map(len, groups.values()))} 张，像素有差异 {changed} 张")
    return int(changed != 0)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("old", type=Path, help="旧版基准目录")
    parser.add_argument("new", type=Path, help="新版基准目录")
    parser.add_argument("--sequence", action="append", choices=SCENES, default=[], help="要求该组逐帧齐全，可重复")
    parser.add_argument("--all-phases", action="store_true", help="同时列出所有细分阶段")
    args = parser.parse_args(argv)
    try:
        return compare(args.old, args.new, args.sequence, args.all_phases)
    except ImportError as err:
        print(f"需要安装 Pillow 和 numpy：{err}", file=sys.stderr)
    except ValueError as err:
        print(f"无法完成对照：{err}", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
