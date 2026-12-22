"""判退化之前核对指令数，排除代码摆放位置造成的假象。

同样的指令换一个二进制，热循环对齐不同就能稳定快慢两三成，多测几批去不掉。指令数不受
摆放位置和机器状态影响，所以耗时判为退化时，用 valgrind 再数一次两侧执行的指令。指令没有变多
就降为“变慢？”：仍写进报告并告警，因为缓存未命中、锁等待这类真实变慢也不增加指令。
"""

import re
import shutil
import subprocess

# 指令数增加不超过这个比例，算没有变多。
SAME = 1.02
# 数每刻指令时多跑的刻数，要盖住每二十刻一次的周期性工作。
STEPS = 40
# 单次计数的时限（秒）。超时就不改判。
LIMIT = 900
STEP_METRICS = ("mean", "p50", "p99")


def instructions(binary, case, n, ticks):
    """场景 case 不超过 n 的各档跑 ticks 刻的指令总数。"""
    cmd = ["valgrind", "--tool=cachegrind", "--cache-sim=no", "--cachegrind-out-file=/dev/null", str(binary),
           "--full", "--only", case, "--max-n", str(n), "--time-only", "--ticks", str(ticks), "--out", "/dev/null"]
    done = subprocess.run(cmd, check=True, capture_output=True, text=True, timeout=LIMIT)
    return int(re.search(r"I\s+refs:\s+([\d,]+)", done.stderr)[1].replace(",", ""))


def ratios(sides, case, n, count=instructions):
    """当前相对基线的指令比：建场景（含预热），以及每刻。"""
    first = [count(s.cases[case], case, n, 1) for s in sides]
    more = [count(s.cases[case], case, n, 1 + STEPS) for s in sides]
    step = [max(b - a, 1) for a, b in zip(first, more, strict=True)]
    return {"setup": first[1] / max(first[0], 1), "step": step[1] / step[0]}


def recheck(rows, sides, count=instructions):
    """给耗时判为退化的档位核对指令数，就地改判并写备注。分配类指标是确定量，不受影响。"""
    for row in rows:
        slow = [k for k, m in row["metrics"].items() if m["verdict"] == "slower" and k in (*STEP_METRICS, "setup")]
        if not slow:
            continue
        if count is instructions and not shutil.which("valgrind"):
            row["note"] += " 没有 valgrind，未核对指令数"
            continue
        print(f"  {row['name']} n={row['n']}: 核对指令数", flush=True)
        try:
            found = ratios(sides, row["name"], row["n"], count)
        except (subprocess.SubprocessError, TypeError) as error:
            row["note"] += f" 指令数没有数成（{type(error).__name__}），维持原判"
            continue
        row["instructions"] = found
        for name in slow:
            if found["setup" if name == "setup" else "step"] <= SAME:
                row["metrics"][name]["verdict"] = "maybe-slower"
        row["note"] += f" 指令数：建场景 ×{found['setup']:.3f}，每刻 ×{found['step']:.3f}"
