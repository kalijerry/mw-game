"""静态核对根 Cargo.toml 的 [workspace.dependencies] 是否均被根工作区成员引用。"""

from pathlib import Path
import tomllib

DEP_SECTIONS = ("dependencies", "dev-dependencies", "build-dependencies")


def _excluded_dirs(root, patterns):
    excluded = set()
    for pattern in patterns:
        cleaned = pattern.rstrip("/") or "."
        for path in root.glob(cleaned):
            if path.exists():
                excluded.add(path.resolve())
    return excluded


def _member_manifests(root, workspace, has_root_package):
    excluded = _excluded_dirs(root, workspace.get("exclude") or ())
    candidates = [root] if has_root_package else []
    for pattern in workspace.get("members") or ():
        cleaned = pattern.rstrip("/") or "."
        candidates.extend(sorted(root.glob(cleaned)))
    seen = set()
    for path in candidates:
        manifest = path / "Cargo.toml"
        if not path.is_dir() or not manifest.is_file():
            continue
        resolved_dir = path.resolve()
        if any(resolved_dir == ex or resolved_dir.is_relative_to(ex) for ex in excluded):
            continue
        resolved_manifest = manifest.resolve()
        if resolved_manifest not in seen:
            seen.add(resolved_manifest)
            yield resolved_manifest


def _iter_dep_tables(data):
    for section in DEP_SECTIONS:
        table = data.get(section)
        if isinstance(table, dict):
            yield table
    targets = data.get("target")
    if isinstance(targets, dict):
        for target_data in targets.values():
            if not isinstance(target_data, dict):
                continue
            for section in DEP_SECTIONS:
                table = target_data.get(section)
                if isinstance(table, dict):
                    yield table


def _collect_workspace_refs(data):
    refs = set()
    for table in _iter_dep_tables(data):
        for key, spec in table.items():
            if not isinstance(spec, dict) or spec.get("workspace") is not True:
                continue
            package = spec.get("package")
            refs.add(package if isinstance(package, str) else key)
    return refs


def unused_workspace_dep_errors(root):
    """返回根工作区 Cargo.toml 中未被任何成员以 workspace = true 引用的依赖错误。"""
    root = Path(root).resolve()
    root_manifest = root / "Cargo.toml"
    if not root_manifest.is_file():
        return []
    manifest = tomllib.loads(root_manifest.read_text(encoding="utf-8"))
    workspace = manifest.get("workspace")
    if not isinstance(workspace, dict):
        return []
    declared = workspace.get("dependencies")
    if not isinstance(declared, dict) or not declared:
        return []
    used = set()
    for member in _member_manifests(root, workspace, isinstance(manifest.get("package"), dict)):
        data = tomllib.loads(member.read_text(encoding="utf-8"))
        used.update(_collect_workspace_refs(data))
    return [
        f"Cargo.toml [workspace.dependencies] 中的 {dep} 未被任何根工作区成员引用"
        for dep in sorted(set(declared) - used)
    ]
