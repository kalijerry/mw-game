"""工作区模块概览自动核对与生成工具：从 3 个工作区清单计算包数、接线包数与内部依赖边。

    python3 -B tools/check_arch_overview.py           校验文档概览块与关键陈述未漂移
    python3 -B tools/check_arch_overview.py --print   打印生成的 Markdown 概览块
    python3 -B tools/check_arch_overview.py --update  写回 docs/overview/README.md 标记区间
"""

from pathlib import Path
import re
import sys
import tomllib

from project_files import ROOT, WORKSPACES, entries

OVERVIEW_DOC = "docs/overview/README.md"
ARCH_DOC = "ARCHITECTURE.md"
ROADMAP_DOC = "ROADMAP.md"
START_MARKER = "<!-- arch-overview:start -->"
END_MARKER = "<!-- arch-overview:end -->"

FORBIDDEN_PHRASES = (
    (ARCH_DOC, "尚未交付联机版本"),
    (ROADMAP_DOC, "进入联机阶段后"),
    (OVERVIEW_DOC, "104 个 Cargo 包"),
    (OVERVIEW_DOC, "e6b6d36"),
)

DEP_SECTIONS = ("dependencies", "dev-dependencies", "build-dependencies")
WS_LABELS = {
    ".": "根工作区",
    "network": "network/",
    "client": "client/",
}


def _read_toml(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def _expand_members(ws_dir, patterns):
    members = []
    for pat in patterns:
        if "*" in pat or "?" in pat:
            members.extend(
                sorted(p.resolve() for p in ws_dir.glob(pat) if (p / "Cargo.toml").is_file())
            )
        else:
            p = (ws_dir / pat).resolve()
            if (p / "Cargo.toml").is_file():
                members.append(p)
    return members


def _dep_target(key, spec, ws_deps):
    if isinstance(spec, dict):
        if spec.get("workspace") and key in ws_deps:
            base = ws_deps[key]
            if isinstance(base, dict) and base.get("package"):
                return base["package"]
        return spec.get("package", key)
    return key


def _collect_table_deps(table, ws_deps, local_names, normal, other, is_normal):
    if not isinstance(table, dict):
        return
    for key, spec in table.items():
        target = _dep_target(key, spec, ws_deps)
        if target in local_names:
            (normal if is_normal else other).add(target)


def _package_edges(data, ws_deps, local_names):
    normal = set()
    other = set()
    for section in DEP_SECTIONS:
        _collect_table_deps(
            data.get(section), ws_deps, local_names, normal, other, section == "dependencies"
        )
    for target_cfg in (data.get("target") or {}).values():
        if not isinstance(target_cfg, dict):
            continue
        for section in DEP_SECTIONS:
            _collect_table_deps(
                target_cfg.get(section),
                ws_deps,
                local_names,
                normal,
                other,
                section == "dependencies",
            )
    return normal, other


def collect_metrics(root):
    """离线读取工作区清单并统计工作区数、包数、目录分布与内部直接依赖边数。"""
    ws_counts = {}
    root_ws_deps = {}
    root_manifest = root / "Cargo.toml"
    if root_manifest.is_file():
        root_ws_deps = _read_toml(root_manifest).get("workspace", {}).get("dependencies", {})

    ws_deps_by_key = {}
    for ws_rel in WORKSPACES:
        ws_key = ws_rel.as_posix()
        ws_dir = (root / ws_rel).resolve()
        ws_path = ws_dir / "Cargo.toml"
        if not ws_path.is_file():
            continue
        data = _read_toml(ws_path)
        ws_deps_by_key[ws_key] = data.get("workspace", {}).get("dependencies", root_ws_deps)
        members = _expand_members(ws_dir, data.get("workspace", {}).get("members", []))
        if "package" in data and ws_dir not in members:
            members.append(ws_dir)
        ws_counts[ws_key] = len(set(members))

    pkgs = []
    for manifest in entries(root):
        if manifest.name != "Cargo.toml":
            continue
        data = _read_toml(manifest)
        if "package" not in data:
            continue
        rel = manifest.parent.relative_to(root).as_posix()
        pkgs.append((data["package"]["name"], rel, data))

    local_names = {name for name, _, _ in pkgs}
    by_dir = {"crates": 0, "apps": 0, "client": 0, "network": 0}
    wiring_mods = 0
    normal_edges = 0
    other_edges = 0
    for name, rel, data in pkgs:
        top = rel.split("/")[0]
        if top in by_dir:
            by_dir[top] += 1
        if name.startswith("mw-mod-"):
            wiring_mods += 1
        ws_key = top if top in ("client", "network") else "."
        ws_deps = ws_deps_by_key.get(ws_key, root_ws_deps)
        normal, other = _package_edges(data, ws_deps, local_names)
        normal_edges += len(normal)
        other_edges += len(other)

    return {
        "workspaces": len(ws_counts),
        "ws_counts": ws_counts,
        "total_packages": len(pkgs),
        "by_dir": by_dir,
        "wiring_mods": wiring_mods,
        "normal_edges": normal_edges,
        "other_edges": other_edges,
        "total_edges": normal_edges + other_edges,
    }


def render_block(metrics):
    """生成带自动核对标记的规模速览 Markdown 片段。"""
    ws_parts = [
        f"{WS_LABELS.get(rel, rel)} {count} 个"
        for rel, count in metrics["ws_counts"].items()
    ]
    d = metrics["by_dir"]
    lines = [
        START_MARKER,
        "以下数字由 `python3 -B tools/check_arch_overview.py` 从各工作区 `Cargo.toml` 自动核对，请勿手改：",
        "",
        "| 指标 | 数值 | 说明 |",
        "| --- | --- | --- |",
        f"| Cargo 工作区 | {metrics['workspaces']} | {'；'.join(ws_parts)} |",
        f"| 本地 Cargo 包总数 | {metrics['total_packages']} | `crates/` {d['crates']}（含 {metrics['wiring_mods']} 个 `mw-mod-*` 接线包）、`apps/` {d['apps']}、`client/` {d['client']}、`network/` {d['network']} |",
        f"| 内部直接依赖边 | {metrics['total_edges']} | 运行期 `[dependencies]` {metrics['normal_edges']} 条，`dev`/`build` {metrics['other_edges']} 条（含目标条件依赖） |",
        END_MARKER,
    ]
    return "\n".join(lines)


def _duplicate_arch_bullets(text):
    seen = {}
    dups = []
    for lineno, line in enumerate(text.splitlines(), 1):
        m = re.match(r"^- `(mw-[a-z0-9-]+)`(\s*)(.+)", line)
        if not m or m.group(3).startswith(("另", "、")):
            continue
        name = m.group(1)
        if name in seen:
            dups.append(f"{ARCH_DOC}:{lineno} 重复登记 `{name}`（首见于第 {seen[name]} 行）")
        else:
            seen[name] = lineno
    return dups


def errors(root):
    """校验 overview 标记块与顶层文档的一致性，返回问题列表。"""
    found = []
    metrics = collect_metrics(root)
    expected = render_block(metrics)
    overview_path = root / OVERVIEW_DOC
    if not overview_path.is_file():
        found.append(f"缺少 {OVERVIEW_DOC}")
    else:
        text = overview_path.read_text(encoding="utf-8")
        pattern = re.compile(
            re.escape(START_MARKER) + r".*?" + re.escape(END_MARKER), re.S
        )
        m = pattern.search(text)
        if not m:
            found.append(f"{OVERVIEW_DOC} 缺少 {START_MARKER} ... {END_MARKER} 自动核对块")
        elif m.group(0) != expected:
            found.append(
                f"{OVERVIEW_DOC} 的模块概览数字已漂移，请运行 python3 -B tools/check_arch_overview.py --update"
            )
    for rel, phrase in FORBIDDEN_PHRASES:
        doc = root / rel
        if doc.is_file() and phrase in doc.read_text(encoding="utf-8"):
            found.append(f"{rel} 仍含过时表述：{phrase}")
    arch = root / ARCH_DOC
    if arch.is_file():
        found.extend(_duplicate_arch_bullets(arch.read_text(encoding="utf-8")))
    return found


def update_overview(root):
    """更新 docs/overview/README.md 中自动核对标记区间的内容。"""
    path = root / OVERVIEW_DOC
    text = path.read_text(encoding="utf-8")
    pattern = re.compile(re.escape(START_MARKER) + r".*?" + re.escape(END_MARKER), re.S)
    block = render_block(collect_metrics(root))
    if not pattern.search(text):
        raise SystemExit(f"{OVERVIEW_DOC} 缺少 {START_MARKER} ... {END_MARKER} 标记")
    updated = pattern.sub(block, text, count=1)
    path.write_text(updated, encoding="utf-8", newline="\n")


def main(args):
    if args == ["--print"]:
        print(render_block(collect_metrics(ROOT)))
        return 0
    if args == ["--update"]:
        update_overview(ROOT)
        print(f"已更新 {OVERVIEW_DOC} 中的工作区模块概览。")
        return 0
    if args:
        print("用法：python3 -B tools/check_arch_overview.py [--print|--update]", file=sys.stderr)
        return 2
    issues = errors(ROOT)
    if issues:
        print("\n".join(issues), file=sys.stderr)
        return 1
    print("工作区模块概览与顶层架构文档核对通过。")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
