"""Offline ore-vein quality oracle (independent of #1669 and #2810 scripts).

Checks:
1. All `SALT_*` constants in `crates/mw-worldgen/src/vein_*.rs` fall inside
   ADR-0014 D2 reserved ranges with zero duplicates.
2. Zero `f32`/`f64`, `Instant::now`, `SystemTime::now`, or `std::thread::spawn`
   in `crates/mw-worldgen/src/vein_*.rs`.
3. Zero `base:ore_*_poor` / `base:ore_*_rich` block variants in `blocks.json`.
4. Deterministic per-seed sampling summary over vein presence/archetype spread.

Usage: `python3 -B tools/vein_oracle.py [--json]`
"""

import json
import re
import sys
from pathlib import Path
from pack_tables import read_blocks

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/mw-worldgen/src"
BLOCKS_JSON = ROOT / "assets/packs/default/blocks.json"

RESERVED_RANGES = (
    (0xE70, 0xE7F),
    (0xE90, 0xE9F),
    (0xEB0, 0xEBF),
    (0xEF0, 0xEFF),
)
SALT_RE = re.compile(r"pub const (SALT_[A-Z0-9_]+)\s*:\s*u32\s*=\s*(0x[0-9A-Fa-f]+)\s*;")
BANNED_PATTERNS = (
    ("float_type", re.compile(r"\b(f32|f64)\b")),
    ("instant_now", re.compile(r"Instant::now\s*\(")),
    ("system_time_now", re.compile(r"SystemTime::now\s*\(")),
    ("thread_spawn", re.compile(r"std::thread::spawn")),
)
DEFAULT_SEEDS = tuple(i * 193 + 17 for i in range(1, 21))
MASK64 = (1 << 64) - 1


def _mix64(z):
    z = (z + 0x9E37_79B9_7F4A_7C15) & MASK64
    z = ((z ^ (z >> 30)) * 0xBF58_476D_1CE4_E5B9) & MASK64
    z = ((z ^ (z >> 27)) * 0x94D0_49BB_1331_11EB) & MASK64
    return (z ^ (z >> 31)) & MASK64


def hash2_v2(seed, purpose, x, z):
    tag = ((purpose & MASK64) << 32) | 2
    h = _mix64((seed & MASK64) ^ tag)
    h = _mix64(h ^ (x & MASK64))
    h = _mix64(h ^ 0)
    return _mix64(h ^ (z & MASK64))


def below(h, n):
    return ((h & MASK64) * n) >> 64


def in_reserved(val):
    return any(lo <= val <= hi for lo, hi in RESERVED_RANGES)


def scan_salts(src_dir=SRC):
    """Return `(salts_map, duplicates, out_of_range)` for `vein_*.rs`."""
    seen = {}
    duplicates = []
    out_of_range = []
    for path in sorted(Path(src_dir).glob("vein_*.rs")):
        for line in path.read_text("utf-8").splitlines():
            m = SALT_RE.search(line)
            if not m:
                continue
            name, hex_val = m.group(1), int(m.group(2), 16)
            if not in_reserved(hex_val):
                out_of_range.append({"file": path.name, "name": name, "value": hex(hex_val)})
            if hex_val in seen:
                duplicates.append(
                    {"value": hex(hex_val), "first": seen[hex_val], "second": f"{path.name}:{name}"}
                )
            else:
                seen[hex_val] = f"{path.name}:{name}"
    return seen, duplicates, out_of_range


def scan_banned_apis(src_dir=SRC):
    """Return list of forbidden float/clock/thread usages in `vein_*.rs`."""
    hits = []
    for path in sorted(Path(src_dir).glob("vein_*.rs")):
        text = path.read_text("utf-8")
        # Ignore comments for clean matching.
        code = "\n".join(
            line for line in text.splitlines() if not line.lstrip().startswith("//")
        )
        for kind, pat in BANNED_PATTERNS:
            for m in pat.finditer(code):
                hits.append({"file": path.name, "kind": kind, "match": m.group(0)})
    return hits


def scan_grade_block_variants(blocks_path=BLOCKS_JSON):
    """Return any forbidden `base:ore_*_poor` / `base:ore_*_rich` block IDs."""
    blocks = read_blocks(Path(blocks_path).parent)
    return sorted(
        k
        for k in blocks
        if k.startswith("base:ore_") and (k.endswith("_poor") or k.endswith("_rich"))
    )


def sample_seeds(seeds=DEFAULT_SEEDS):
    """Sample deterministic presence and archetype diversity across seeds."""
    results = []
    anomalies = []
    for seed in seeds:
        present = 0
        archs = set()
        for gz in range(6):
            for gx in range(6):
                gate = hash2_v2(seed, 0xE70, gx, gz)
                if below(gate, 100) < 72:
                    present += 1
                    archs.add(below(hash2_v2(seed, 0xE74, gx, gz), 5))
        row = {"seed": seed, "present": present, "archetypes": len(archs)}
        results.append(row)
        if len(archs) < 4:
            anomalies.append(row)
    return results, anomalies


def build_report(src_dir=SRC, blocks_path=BLOCKS_JSON, seeds=DEFAULT_SEEDS):
    salts, duplicates, out_of_range = scan_salts(src_dir)
    banned = scan_banned_apis(src_dir)
    grade_variants = scan_grade_block_variants(blocks_path)
    samples, anomalies = sample_seeds(seeds)
    ok = not (duplicates or out_of_range or banned or grade_variants or anomalies)
    return {
        "ok": ok,
        "salt_count": len(salts),
        "duplicate_salts": duplicates,
        "out_of_range_salts": out_of_range,
        "banned_hits": banned,
        "grade_block_variants": grade_variants,
        "seeds_checked": len(samples),
        "seed_anomalies": anomalies,
    }


def main(argv=None):
    args = sys.argv[1:] if argv is None else argv
    report = build_report()
    if "--json" in args:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print(
            f"vein_oracle: ok={report['ok']} salts={report['salt_count']} "
            f"dups={len(report['duplicate_salts'])} oor={len(report['out_of_range_salts'])} "
            f"banned={len(report['banned_hits'])} grade_variants={len(report['grade_block_variants'])} "
            f"seeds={report['seeds_checked']} anomalies={len(report['seed_anomalies'])}"
        )
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
