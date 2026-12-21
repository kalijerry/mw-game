"""性能基准的执行层：构建示例、绑核、启动、收集逐刻原始样本、准备对照版本。

新增一组场景：写一个示例，支持 --list、--only、--warmup、--ticks、--time-only、--full、
--out，用 `scale_curve/tick.rs` 输出 mw-game/scale-samples/v1，再在 SUITES 登记一行。
"""

import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FORMAT = "mw-game/scale-samples/v1"
# 工作区目录、包名、示例名、场景源码（对照版本默认换成当前版本的这些文件）。
SUITES = [
    (".", "mw-headless", "scale_curve", "apps/mw-headless/examples"),
    ("network", "mw-network", "publish_curve", "network/examples"),
]


def run(cmd, **kwargs):
    print("+", " ".join(map(str, cmd)), flush=True)
    return subprocess.run(cmd, check=True, **kwargs)


def pick_cpus(want):
    """返回要绑的核列表文本；空串表示不绑，第二项为不绑的原因。"""
    if want == "off":
        return "", "按参数关闭"
    if not hasattr(os, "sched_getaffinity") or not shutil.which("taskset"):
        return "", f"{platform.system()} 上没有 taskset，已降级为不绑核"
    # auto 取可用核里编号最大的一个，避开通常处理中断的低编号核。
    return (str(max(os.sched_getaffinity(0))) if want == "auto" else want), ""


class Side:
    """一个待测版本：源码树加构建好的示例。"""

    def __init__(self, label, tree, suites=SUITES):
        self.label, self.tree, self.bins, self.cases = label, Path(tree), {}, {}
        for workspace, package, example, _ in suites:
            cwd = self.tree / workspace
            run(["cargo", "build", "--release", "--locked", "-p", package, "--example", example], cwd=cwd)
            target = Path(os.environ.get("CARGO_TARGET_DIR", cwd / "target"))
            built = target / "release" / "examples" / (example + (".exe" if os.name == "nt" else ""))
            # 两侧共用 CARGO_TARGET_DIR 时后构建的会覆盖先构建的，各存一份副本。
            keep = Path(tempfile.mkdtemp(prefix=f"mw-bench-{label}-")) / built.name
            shutil.copy2(built, keep)
            listed = subprocess.run([keep, "--list"], check=True, capture_output=True, text=True, encoding="utf-8")
            for line in listed.stdout.splitlines():
                self.cases[line.split()[0]] = keep

    def launch(self, case, flags, cpus):
        """启动一次，返回该场景的报告对象。"""
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "samples.json"
            pin = ["taskset", "-c", cpus] if cpus else []
            subprocess.run([*pin, self.cases[case], "--only", case, *flags, "--out", out], check=True)
            doc = json.loads(out.read_text(encoding="utf-8"))
        if doc["format"] != FORMAT:
            raise ValueError(f"不是 {FORMAT} 报告")
        if cpus and doc["cpus"] != cpus:
            raise RuntimeError(f"绑核未生效：要求 {cpus}，实际 {doc['cpus']}")
        return doc


class Series:
    """一侧某个场景的多轮样本，按档位归集。"""

    def __init__(self):
        self.meta, self.tiers = {}, {}

    def add(self, doc):
        case = doc["cases"][0]
        self.meta = {k: case[k] for k in ("name", "unit", "cap_note")}
        self.meta |= {k: doc[k] for k in ("seed", "tick_ms")}
        for tier in case["tiers"]:
            kept = self.tiers.setdefault(tier["n"], {"rounds": [], "setups": []})
            for key in ("digest", "warmup", "ticks"):
                if kept.setdefault(key, tier[key]) != tier[key]:
                    raise RuntimeError(f"{case['name']} n={tier['n']} 各轮的 {key} 不同，场景不确定")
            kept["rounds"].append(tier["samples_ns"])
            kept["setups"].append(tier["setup_ns"])
            for key in ("allocs_per_step", "bytes_per_step", "live_bytes"):
                if key in tier:
                    kept[key] = tier[key]


def collect(sides, case, rounds, flags, cpus):
    """交替启动各侧（ABBA 次序抵消缓慢漂移），返回与 sides 同序的 Series。"""
    series = [Series() for _ in sides]
    for index in range(rounds):
        order = list(zip(sides, series, strict=True))
        for side, kept in order if index % 2 == 0 else reversed(order):
            extra = flags if index == 0 else [*flags, "--time-only"]
            kept.add(side.launch(case, extra, cpus))
    return series


def git(*args, cwd=ROOT):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


def checkout(ref, where, overlay=True, suites=SUITES):
    """在独立工作树里检出 ref。overlay 时换上当前版本的场景源码，两侧只差生产代码。"""
    try:
        commit = git("rev-parse", "--verify", f"{ref}^{{commit}}")
    except subprocess.CalledProcessError:
        run(["git", "fetch", "--depth=1", "origin", ref], cwd=ROOT)
        commit = git("rev-parse", "FETCH_HEAD")
    run(["git", "worktree", "add", "--detach", "--force", str(where), commit], cwd=ROOT)
    for *_, example, source in suites if overlay else []:
        shutil.copy2(ROOT / source / f"{example}.rs", where / source / f"{example}.rs")
        shutil.rmtree(where / source / "scale_curve", ignore_errors=True)
        shutil.copytree(ROOT / source / "scale_curve", where / source / "scale_curve")
    return commit


def drop_checkout(where):
    subprocess.run(["git", "worktree", "remove", "--force", str(where)], cwd=ROOT, check=False)


def machine(cpus, reason):
    """测量环境，写进报告。"""
    model = platform.processor()
    info = Path("/proc/cpuinfo")
    if info.exists():
        lines = info.read_text(encoding="utf-8").splitlines()
        model = next((x.split(":", 1)[1].strip() for x in lines if x.startswith("model name")), model)
    rustc = subprocess.run(["rustc", "--version"], capture_output=True, text=True, check=True).stdout.strip()
    return {
        "os": platform.system(), "arch": platform.machine(), "cpu": model, "logical_cpus": os.cpu_count(),
        "rustc": rustc, "pinned": cpus or None, "unpinned_reason": reason or None, "python": sys.version.split()[0],
    }
