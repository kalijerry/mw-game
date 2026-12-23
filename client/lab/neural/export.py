"""把训练脚本产出的 npz 权重换成游戏读取的 .mwnn。用法：export.py 输入.npz 输出.mwnn 结构名。

格式：4 字节 "MWNN"，小端 u32 版本 1，u32 头长度，UTF-8 JSON
{"arch": 结构名, "tensors": [{"name", "shape"}]}，随后按同一顺序紧排小端 f32。
"""

import json
import struct
import sys

import numpy as np


def pack(arch, tensors):
    """`tensors` 是按写入顺序排列的 (名字, 数组)。"""
    head = json.dumps(
        {"arch": arch, "tensors": [{"name": n, "shape": list(a.shape)} for n, a in tensors]},
        separators=(",", ":"),
    ).encode()
    body = b"".join(np.ascontiguousarray(a, "<f4").tobytes() for _, a in tensors)
    return b"MWNN" + struct.pack("<II", 1, len(head)) + head + body


def main(source, target, arch):
    with np.load(source, allow_pickle=False) as data:
        tensors = [(k, data[k]) for k in data.files if k not in ("config", "version")]
    with open(target, "xb") as out:
        out.write(pack(arch, tensors))


if __name__ == "__main__":
    main(*sys.argv[1:4])
