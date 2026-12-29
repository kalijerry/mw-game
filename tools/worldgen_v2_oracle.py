"""生成器 v2 独立参考校验脚本（不触碰 #1669 专用 worldgen_oracle.py）。

验证三项契约：
1. `crates/mw-worldgen/src/` 全部 v2 盐值常量零重复、零越界；
2. `version = 2` 散列流与 `v1` 严格隔离；
3. `cave_graph`（salt `0xE10..=0xE19`）MST 排序、桥边对称与顺序无关摘要。

用法：`python3 -B tools/worldgen_v2_oracle.py` 输出摘要；加 `--json` 输出 JSON。
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/mw-worldgen/src"
MASK64 = (1 << 64) - 1
I64_MASK = (1 << 64) - 1
VER = 2
REGION = 256
NODE_MARGIN = 24
SALT_GRAPH_COUNT = 0xE10
SALT_GRAPH_X = 0xE11
SALT_GRAPH_Y = 0xE12
SALT_GRAPH_Z = 0xE13
SALT_GRAPH_KIND = 0xE14
SALT_GRAPH_LOOP_GATE = 0xE15
SALT_GRAPH_CTRL = 0xE16
SEEDS = (42, 2026)

NODE_KINDS = (
    "A1Sinkhole", "A2Travertine", "A3CollapseDome", "A4FaultRift", "A5FungalVault",
    "A6BasaltTube", "A7Aquifer", "A8Geode", "A8Halite", "A9Geothermal",
)

EXPECTED_RANGES = (
    (0xD00, 0xDFF),
    (0xE00, 0xEFF),
    (0xF00, 0xF3F),
    (0xF40, 0xF7F),
)


def u64(x):
    return x & MASK64


def rotl64(x, n):
    x &= MASK64
    return ((x << n) | (x >> (64 - n))) & MASK64


def mix64(z):
    z = u64(z + 0x9E37_79B9_7F4A_7C15)
    z = u64((z ^ (z >> 30)) * 0xBF58_476D_1CE4_E5B9)
    z = u64((z ^ (z >> 27)) * 0x94D0_49BB_1331_11EB)
    return u64(z ^ (z >> 31))


def hash3_versioned(version, seed, purpose, x, y, z):
    tag = (u64(purpose) << 32) | u64(version)
    h = mix64(u64(seed) ^ tag)
    h = mix64(h ^ u64(x))
    h = mix64(h ^ u64(y))
    return mix64(h ^ u64(z))


def hash2_versioned(version, seed, purpose, x, z):
    return hash3_versioned(version, seed, purpose, x, 0, z)


def below(h, n):
    return (u64(h) * n) >> 64


def to_i64(u):
    u &= MASK64
    return u - (1 << 64) if u >= (1 << 63) else u


def fnv1a_step(h, v):
    data = u64(v).to_bytes(8, "little")
    for b in data:
        h = u64((h ^ b) * 0x0000_0100_0000_01B3)
    return h


def scan_salts(src_dir=SRC):
    """扫描源码中全部 `SALT_* : u32 = 0x...` 常量并返回错误与映射表。"""
    pat = re.compile(
        r"pub(?:\(crate\))?\s+const\s+(SALT_\w+)\s*:\s*u32\s*=\s*(0x[0-9A-Fa-f]+)\s*;"
    )
    by_val = {}
    by_name = {}
    errors = []
    for path in sorted(src_dir.rglob("*.rs")):
        text = path.read_text(encoding="utf-8")
        rel = path.relative_to(src_dir).as_posix()
        for m in pat.finditer(text):
            name, raw = m.group(1), m.group(2)
            val = int(raw, 16)
            if not any(lo <= val <= hi for lo, hi in EXPECTED_RANGES):
                errors.append(f"盐值越界: {name}={raw} ({rel})")
            if name in by_name:
                errors.append(f"盐值名重复: {name} ({rel} vs {by_name[name][1]})")
            if val in by_val:
                errors.append(f"盐值数值碰撞: {raw} ({name} in {rel} vs {by_val[val][0]} in {by_val[val][1]})")
            by_name[name] = (val, rel)
            by_val[val] = (name, rel)
    return by_val, errors


def region_nodes(seed, rx, rz):
    count = 2 + below(hash2_versioned(VER, seed, SALT_GRAPH_COUNT, rx, rz), 3)
    span = REGION - 2 * NODE_MARGIN
    nodes = []
    for local in range(count):
        h = lambda salt: hash3_versioned(VER, seed, salt, rx, local, rz)
        hk = h(SALT_GRAPH_KIND)
        nodes.append({
            "id": (rx, rz, local),
            "x": rx * REGION + NODE_MARGIN + below(h(SALT_GRAPH_X), span),
            "y": 10 + below(h(SALT_GRAPH_Y), 37),
            "z": rz * REGION + NODE_MARGIN + below(h(SALT_GRAPH_Z), span),
            "kind": NODE_KINDS[below(hk, len(NODE_KINDS))],
            "radius": 6 + below(rotl64(hk, 17), 7),
        })
    return nodes


def edge_dist_sq(a, b):
    dx, dy, dz = a["x"] - b["x"], a["y"] - b["y"], a["z"] - b["z"]
    return dx * dx + dz * dz + 2 * dy * dy


def edge_key(a, b):
    u, v = (a["id"], b["id"]) if a["id"] < b["id"] else (b["id"], a["id"])
    return (edge_dist_sq(a, b), u, v)


def trunc_div2(v):
    return v // 2 if v >= 0 else -((-v) // 2)


def build_edge(seed, a, b):
    n_from, n_to = (a, b) if a["id"] < b["id"] else (b, a)
    u, v = n_from["id"], n_to["id"]
    ha = hash3_versioned(VER, seed, SALT_GRAPH_CTRL, u[0], u[2], u[1])
    hb = hash3_versioned(VER, seed, SALT_GRAPH_CTRL, v[0], v[2], v[1])
    h = hash2_versioned(VER, seed, SALT_GRAPH_CTRL, to_i64(ha), to_i64(hb))
    cy = trunc_div2(n_from["y"] + n_to["y"]) + below(rotl64(h, 16), 9) - 4
    ctrl = (
        trunc_div2(n_from["x"] + n_to["x"]) + below(h, 21) - 10,
        max(6, min(52, cy)),
        trunc_div2(n_from["z"] + n_to["z"]) + below(rotl64(h, 32), 21) - 10,
    )
    width = 4 + below(rotl64(h, 48), 3)
    height = 4 + below(rotl64(h, 52), 3)
    return {"a": u, "b": v, "ctrl": ctrl, "width": width, "height": height}


def diagonal_loop_open(seed, r1, r2):
    a, b = (r1, r2) if r1 < r2 else (r2, r1)
    ha = to_i64(hash2_versioned(VER, seed, SALT_GRAPH_LOOP_GATE, a[0], a[1]))
    hb = to_i64(hash2_versioned(VER, seed, SALT_GRAPH_LOOP_GATE, b[0], b[1]))
    return below(hash2_versioned(VER, seed, SALT_GRAPH_LOOP_GATE, ha, hb), 100) < 25


def region_mst_edges(seed, rx, rz):
    nodes = region_nodes(seed, rx, rz)
    pairs = []
    for i in range(len(nodes)):
        for j in range(i + 1, len(nodes)):
            pairs.append((edge_key(nodes[i], nodes[j]), i, j))
    pairs.sort(key=lambda p: p[0])
    parent = list(range(len(nodes)))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    out = []
    for _, i, j in pairs:
        ri, rj = find(i), find(j)
        if ri != rj:
            parent[ri] = rj
            out.append(build_edge(seed, nodes[i], nodes[j]))
    out.sort(key=lambda e: (e["a"], e["b"]))
    return out


def bridge_edge(seed, r1, r2):
    dx, dz = abs(r1[0] - r2[0]), abs(r1[1] - r2[1])
    if dx + dz != 1 and not (dx == 1 and dz == 1 and diagonal_loop_open(seed, r1, r2)):
        return None
    na, nb = region_nodes(seed, r1[0], r1[1]), region_nodes(seed, r2[0], r2[1])
    best = min(
        ((edge_key(a, b), a, b) for a in na for b in nb),
        key=lambda t: t[0],
    )
    return build_edge(seed, best[1], best[2])


def collect_edges(seed, regions):
    seen = {}
    for crx, crz in regions:
        rs = [(crx + dx, crz + dz) for dz in (-1, 0, 1) for dx in (-1, 0, 1)]
        for rx, rz in rs:
            for e in region_mst_edges(seed, rx, rz):
                seen[(e["a"], e["b"])] = e
        for i in range(len(rs)):
            for j in range(i + 1, len(rs)):
                e = bridge_edge(seed, rs[i], rs[j])
                if e is not None:
                    seen[(e["a"], e["b"])] = e
    return [seen[k] for k in sorted(seen)]


def edges_digest(edges):
    """与 Rust 测试对齐的 64 位 FNV-1a 规范边集摘要。"""
    h = 0xCBF2_9CE4_8422_2325
    for e in edges:
        for v in (*e["a"], *e["b"], *e["ctrl"], e["width"], e["height"]):
            h = fnv1a_step(h, v)
    return h


def verify_all():
    by_val, salt_errors = scan_salts()
    errors = list(salt_errors)
    if not by_val:
        errors.append("未扫描到任何 v2 盐值常量")
    v1_h = hash3_versioned(1, 42, SALT_GRAPH_COUNT, 0, 0, 0)
    v2_h = hash3_versioned(2, 42, SALT_GRAPH_COUNT, 0, 0, 0)
    if v1_h == v2_h:
        errors.append("v1 与 v2 版本化散列未隔离")

    regions = [(rx, rz) for rz in (-1, 0, 1) for rx in (-1, 0, 1)]
    summaries = {}
    for seed in SEEDS:
        fwd = collect_edges(seed, regions)
        rev = collect_edges(seed, list(reversed(regions)))
        if fwd != rev:
            errors.append(f"seed={seed} 规范边集受输入顺序影响")
        for rx, rz in regions:
            for d_rx, d_rz in ((1, 0), (0, 1), (1, 1), (1, -1)):
                r1, r2 = (rx, rz), (rx + d_rx, rz + d_rz)
                if bridge_edge(seed, r1, r2) != bridge_edge(seed, r2, r1):
                    errors.append(f"seed={seed} 桥边不对称: {r1} <-> {r2}")
        summaries[str(seed)] = {
            "edge_count": len(fwd),
            "digest": f"{edges_digest(fwd):016x}",
        }
    return {
        "salt_count": len(by_val),
        "version_isolated": v1_h != v2_h,
        "hash_v2_sample": f"{v2_h:016x}",
        "seeds": summaries,
        "errors": errors,
    }


def main(argv):
    report = verify_all()
    if "--json" in argv:
        print(json.dumps(report, indent=2, ensure_ascii=False))
    else:
        print(f"salt_count={report['salt_count']} errors={len(report['errors'])}")
        for seed, info in report["seeds"].items():
            print(f"seed={seed} edges={info['edge_count']} digest={info['digest']}")
        for err in report["errors"]:
            print(f"ERROR: {err}", file=sys.stderr)
    return 1 if report["errors"] else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
