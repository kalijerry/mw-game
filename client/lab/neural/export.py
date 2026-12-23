"""把训练脚本的权重换成游戏读取的 .mwnn。

用法：export.py 输入 输出.mwnn [结构名]。输入可以是训练脚本产出的 npz，
或客户端内置的 model.txt（开头一行 MWAIB1）。

格式：4 字节 "MWNN"，小端 u32 版本 1，u32 头长度，UTF-8 JSON
{"arch": 结构名, "tensors": [{"name", "shape"}]}，随后按同一顺序紧排小端 f32。
"""

import json
import struct
import sys
import zlib

import numpy as np

ARCH = "mw-recon-filter-v1"


def pack(arch, tensors):
    """`tensors` 是按写入顺序排列的 (名字, 数组)。"""
    head = json.dumps(
        {"arch": arch, "tensors": [{"name": n, "shape": list(a.shape)} for n, a in tensors]},
        separators=(",", ":"),
    ).encode()
    body = b"".join(np.ascontiguousarray(a, "<f4").tobytes() for _, a in tensors)
    return b"MWNN" + struct.pack("<II", 1, len(head)) + head + body


def from_model_txt(text):
    """MWAIB1：每行一段十六进制小端 f32，按着色器的排布；末行是 adler32。"""
    lines = text.split()
    raw = bytes.fromhex("".join(lines[1:-1]))
    if lines[0] != "MWAIB1" or zlib.adler32(raw) != int(lines[-1], 16):
        raise ValueError("model.txt 开头或校验不对")
    flat = np.frombuffer(raw, "<f4")
    if flat.size != 1036 + 1036 + 100:
        raise ValueError("model.txt 参数个数不对")
    at = 0

    def take(*shape):
        nonlocal at
        size = int(np.prod(shape))
        at += size
        return flat[at - size : at].reshape(shape)

    def pointwise(outputs, inputs):
        # 存放时按 4×4 分块，块内先输入后输出（列主序矩阵）。
        blocks = take(outputs // 4, inputs // 4, 4, 4)
        return blocks.transpose(0, 3, 1, 2).reshape(outputs, inputs, 1, 1)

    tensors = []
    for side in ("still", "motion"):
        for layer, outputs, inputs in ((0, 16, 24), (2, 16, 1), (4, 16, 16), (6, 12, 16)):
            if layer == 2:
                weight = take(9, 16).T.reshape(16, 1, 3, 3)
            else:
                weight = pointwise(outputs, inputs)
            tensors.append((f"{side}.net.{layer}.weight", weight))
            tensors.append((f"{side}.net.{layer}.bias", take(outputs)))
    tensors.append(("gate.net.0.weight", take(2, 10, 4).transpose(0, 2, 1).reshape(8, 10)))
    tensors.append(("gate.net.0.bias", take(8)))
    tensors.append(("gate.net.2.weight", take(1, 8)))
    tensors.append(("gate.net.2.bias", take(1)))
    return tensors


def main(source, target, arch=ARCH):
    if source.endswith(".txt"):
        with open(source, encoding="ascii") as stream:
            tensors = from_model_txt(stream.read())
    else:
        with np.load(source, allow_pickle=False) as data:
            tensors = [(k, data[k]) for k in data.files if k not in ("config", "version")]
    with open(target, "xb") as out:
        out.write(pack(arch, tensors))


if __name__ == "__main__":
    main(*sys.argv[1:4])
