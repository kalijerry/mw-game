#!/usr/bin/env python3
"""并行跑材质包测试：每个测试模块一个进程，特别慢的几项单独再开一个。

用法：python3 -B tools/run_pack_tests.py [--jobs N] [--list]
要先装 Pillow 和 numpy（版本见 pack-art.yml）。不按单个测试方法拆：同一模块里的测试共用生成好的贴图，拆开反而重复生成。
"""

import argparse
import os
import subprocess
import sys
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
EXTRA = ("test_rigs", "test_camera_atlas")


# 单独开进程的慢项：它和所在模块的其他测试不共用中间结果。
ALONE = tuple(f"test_pack.PackTests.test_size_{n}_is_valid_native_where_drawn_and_deterministic" for n in (32, 64))


def cases(suite):
    for item in suite:
        yield from cases(item) if isinstance(item, unittest.TestSuite) else [item]


def units():
    """每个元素是一个进程要跑的测试名列表。导入失败的模块也在其中，跑的时候照样报错。"""
    sys.path.insert(0, str(TOOLS))
    loader = unittest.TestLoader()
    names = sorted(p.stem for p in TOOLS.glob("test_*pack*.py")) + list(EXTRA)
    found = [[name] for name in ALONE]
    for name in names:
        if not any(a.startswith(name + ".") for a in ALONE):
            found.append([name])
            continue
        rest = [c.id() for c in cases(loader.loadTestsFromName(name)) if c.id() not in ALONE]
        found.append(rest)
    return found


def run(unit):
    start = time.monotonic()
    env = os.environ | {"PYTHONPATH": str(TOOLS)}
    done = subprocess.run([sys.executable, "-W", "ignore", "-B", "-m", "unittest", *unit],
                          cwd=TOOLS.parent, env=env, capture_output=True, text=True)
    label = unit[0] if len(unit) == 1 else unit[0].split(".")[0] + "（其余）"
    return label, done.returncode, done.stdout + done.stderr, time.monotonic() - start


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    parser.add_argument("--list", action="store_true")
    args = parser.parse_args(argv)
    todo = units()
    if args.list:
        print("\n".join(" ".join(unit) for unit in todo))
        return 0
    failed = []
    with ThreadPoolExecutor(args.jobs) as pool:
        for unit, code, output, seconds in pool.map(run, todo):
            print(f"{'过' if code == 0 else '不过'} {seconds:6.1f}s {unit}", flush=True)
            if code:
                failed.append((unit, output))
    for unit, output in failed:
        print(f"\n===== {unit}\n{output[-6000:]}")
    print(f"\n{len(todo)} 项，{len(failed)} 项不过")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
