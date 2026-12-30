"""对照正式 v2 本土区块。基线工作树须检出要比较的主线提交。

python -B crates/mw-worldgen/tests/hot_path/compare.py --base <基线工作树> --work <产物目录>
"""

import argparse
import hashlib
import json
import os
import shutil
import statistics
import subprocess
from pathlib import Path


def build(repo: Path, work: Path, label: str) -> Path:
    project = work / label
    project.mkdir(parents=True, exist_ok=True)
    probe = (Path(__file__).parent / "probe.rs").resolve().as_posix()
    crates = repo / "crates"
    manifest = f"""
[package]
name = "worldgen-probe"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "worldgen-probe"
path = {json.dumps(probe)}
[dependencies]
"""
    for name in ("mw-world", "mw-mod-worldext"):
        manifest += f'{name} = {{ path = {json.dumps((crates / name).as_posix())} }}\n'
    file = project / "Cargo.toml"
    file.write_text(manifest, encoding="utf-8")
    shutil.copyfile(repo / "Cargo.lock", project / "Cargo.lock")
    target = project / "target"
    subprocess.run(
        ["cargo", "build", "--release", "--manifest-path", file, "--target-dir", target],
        cwd=repo,
        check=True,
    )
    name = "worldgen-probe.exe" if os.name == "nt" else "worldgen-probe"
    return target / "release" / name


def compare(base: Path, candidate: Path, rounds: int) -> None:
    expected, actual = (
        subprocess.check_output([exe, "dump"]) for exe in (base, candidate)
    )
    if expected != actual:
        first = next(
            (i for i, pair in enumerate(zip(expected, actual)) if pair[0] != pair[1]),
            min(len(expected), len(actual)),
        )
        raise SystemExit(f"首个不一致字节 {first}，长度 {len(expected)} / {len(actual)}")
    print(f"区块逐格和修订号一致，{len(actual)} 字节，SHA-256 {hashlib.sha256(actual).hexdigest()}")
    cases = {}
    for i in range(rounds):
        order = (base, candidate) if i % 2 == 0 else (candidate, base)
        for exe in order:
            for row in subprocess.check_output([exe], text=True).splitlines():
                name, count, cold, warm, _, worst = row.split(",")
                case = cases.setdefault((name, int(count)), {base: [], candidate: []})
                case[exe].append((float(cold), float(warm), float(worst)))
    for (name, count), timings in cases.items():
        before, after = (list(zip(*timings[exe])) for exe in (base, candidate))
        line = [f"{name} ({count} chunks)"]
        for tag, old, new in zip(("cold", "warm"), before, after):
            a, b = statistics.median(old), statistics.median(new)
            line.append(f"{tag} {a:.3f}->{b:.3f} ms ({count * 1000 / a:.0f}->{count * 1000 / b:.0f} chunks/s)")
        line.append(f"warm max {max(before[2]):.3f}->{max(after[2]):.3f} ms")
        print(" | ".join(line))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, required=True)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
    if args.rounds < 2:
        parser.error("--rounds 至少为 2")
    root = Path(__file__).resolve().parents[4]
    work = args.work.resolve()
    base = build(args.base.resolve(), work, "base")
    candidate = build(root, work, "candidate")
    compare(base, candidate, args.rounds)


if __name__ == "__main__":
    main()

