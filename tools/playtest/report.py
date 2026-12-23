"""真实玩家试玩反馈报告生成、脱敏、去重与草稿分诊载荷（严禁自动发单）。"""

from __future__ import annotations

import argparse
import json
from pathlib import Path, PurePosixPath
import re
from typing import Any, Sequence

VALID_CATEGORIES = (
    "bug", "ux", "visual", "audio",
    "performance", "accessibility", "progression", "soft_lock",
)
VALID_SEVERITIES = ("blocker", "major", "minor", "nit")
SEVERITY_ORDER = {name: idx for idx, name in enumerate(VALID_SEVERITIES)}
SCHEMA_VERSION = 1

_FNV_OFFSET = 0xCBF29CE484222325
_FNV_PRIME = 0x0100000001B3
_FNV_MASK = 0xFFFFFFFFFFFFFFFF

_HOME_UNIX_RE = re.compile(r"(?:/Users|/home)/[^/\s\"'<>]+")
_HOME_WIN_RE = re.compile(r"[A-Za-z]:\\Users\\[^\\\s\"'<>]+")
_AUTH_SCHEME_RE = re.compile(r"(?i)\b(bearer|basic)(\s+)[A-Za-z0-9._\-+/=]+")
_SECRET_KV_RE = re.compile(
    r"(?i)\b((?:MW_PROBE_TOKEN|probe_token|auth_token|access_token|session_token|token|authorization)"
    r"['\"]?\s*[:=]\s*)(?!(?:bearer|basic)\s+<REDACTED>)"
    r"(?:(['\"])(?:\\.|(?!\2).)*\2|[^\s,;}\])'\"]+)"
)


def _redact_kv(match: re.Match[str]) -> str:
    prefix, quote = match.group(1), match.group(2)
    return f"{prefix}{quote}<REDACTED>{quote}" if quote else f"{prefix}<REDACTED>"


def dedup_fingerprint(category: str, title: str, key_component: str) -> str:
    """与 mw-playtest::dedup_fingerprint 逐字节一致的 FNV-1a 64 位指纹。"""
    if category not in VALID_CATEGORIES:
        raise ValueError(f"无效的问题类别：{category!r}")
    h = _FNV_OFFSET

    def feed(byte: int) -> None:
        nonlocal h
        h ^= byte
        h = (h * _FNV_PRIME) & _FNV_MASK

    def feed_norm(text: str) -> None:
        prev_space = False
        for ch in text.strip():
            if ch.isspace():
                if not prev_space:
                    feed(ord(" "))
                    prev_space = True
            else:
                prev_space = False
                norm = ch.lower() if "A" <= ch <= "Z" else ch
                for byte in norm.encode("utf-8"):
                    feed(byte)

    for byte in category.encode("ascii"):
        feed(byte)
    feed(0)
    feed_norm(title)
    feed(0)
    feed_norm(key_component)
    return f"pt-{h:016x}"


def sanitize_text(text: str, *, extra_secrets: Sequence[str] = ()) -> str:
    """脱敏本机主目录路径与探针/会话令牌。"""
    out = text
    for secret in extra_secrets:
        if secret:
            out = out.replace(secret, "<REDACTED>")
    home = str(Path.home())
    if home and len(home) > 1:
        out = out.replace(home, "<HOME>")
        out = out.replace(home.replace("\\", "/"), "<HOME>")
    out = _HOME_UNIX_RE.sub("<HOME>", out)
    out = _HOME_WIN_RE.sub("<HOME>", out)
    out = _AUTH_SCHEME_RE.sub(r"\1\2<REDACTED>", out)
    out = _SECRET_KV_RE.sub(_redact_kv, out)
    return out


def sanitize_value(value: Any, *, extra_secrets: Sequence[str] = ()) -> Any:
    """递归脱敏 JSON 兼容数据结构中的字符串。"""
    if isinstance(value, str):
        return sanitize_text(value, extra_secrets=extra_secrets)
    if isinstance(value, list):
        return [sanitize_value(item, extra_secrets=extra_secrets) for item in value]
    if isinstance(value, dict):
        return {k: sanitize_value(v, extra_secrets=extra_secrets) for k, v in value.items()}
    return value


def normalize_evidence_ref(raw: str) -> str:
    """将证据引用规范化为安全的相对路径，拒绝绝对路径或目录穿越。"""
    norm = sanitize_text(raw).replace("\\", "/").strip()
    path = PurePosixPath(norm)
    if not norm or norm.startswith("<HOME>") or path.is_absolute() or ".." in path.parts or (len(norm) >= 2 and norm[1] == ":"):
        raise ValueError(f"证据引用必须为相对路径：{raw!r}")
    return path.as_posix()


def normalize_finding(item: dict[str, Any], *, extra_secrets: Sequence[str] = ()) -> dict[str, Any]:
    """校验、补全指纹并脱敏单条试玩发现。"""
    category = item.get("category")
    severity = item.get("severity")
    if category not in VALID_CATEGORIES:
        raise ValueError(f"无效的问题类别：{category!r}")
    if severity not in VALID_SEVERITIES:
        raise ValueError(f"无效的严重程度：{severity!r}")
    title = sanitize_text(str(item.get("title", "")).strip(), extra_secrets=extra_secrets)
    summary = sanitize_text(str(item.get("summary", "")).strip(), extra_secrets=extra_secrets)
    if not title or not summary:
        raise ValueError("发现项 title 与 summary 不能为空")
    key_component = str(item.get("key_component", title))
    fingerprint = item.get("fingerprint") or dedup_fingerprint(category, title, key_component)
    repro = [sanitize_text(str(step), extra_secrets=extra_secrets) for step in item.get("repro_steps", ())]
    evidence = [normalize_evidence_ref(str(ref)) for ref in item.get("evidence_refs", ())]
    out: dict[str, Any] = {
        "fingerprint": fingerprint,
        "category": category,
        "severity": severity,
        "title": title,
        "summary": summary,
    }
    if repro:
        out["repro_steps"] = repro
    if evidence:
        out["evidence_refs"] = evidence
    location = item.get("location")
    if location is not None:
        if not isinstance(location, list) or len(location) != 3 or not all(isinstance(n, int) and not isinstance(n, bool) for n in location):
            raise ValueError("location 必须为 3 个 64 位整数组成的数组")
        out["location"] = location
    return out


def deduplicate_findings(findings: Sequence[dict[str, Any]]) -> list[dict[str, Any]]:
    """按 fingerprint 原地去重，保留首次出现并保持原顺序。"""
    seen: set[str] = set()
    result: list[dict[str, Any]] = []
    for item in findings:
        fp = item["fingerprint"]
        if fp not in seen:
            seen.add(fp)
            result.append(item)
    return result


def build_feedback_report(
    *,
    mission_id: str,
    persona_id: str,
    profile: str,
    clock_mode: str,
    completed: bool,
    summary: str,
    findings: Sequence[dict[str, Any]] = (),
    steps_taken: int = 0,
    sim_ticks_elapsed: int = 0,
    evidence_manifest: str | None = None,
    extra_secrets: Sequence[str] = (),
) -> dict[str, Any]:
    """构建符合 mw-playtest FeedbackReport 契约的脱敏去重报告。"""
    normalized = [normalize_finding(item, extra_secrets=extra_secrets) for item in findings]
    report: dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "mission_id": mission_id,
        "persona_id": persona_id,
        "profile": profile,
        "clock_mode": clock_mode,
        "completed": bool(completed),
        "summary": sanitize_text(summary, extra_secrets=extra_secrets),
        "steps_taken": int(steps_taken),
        "sim_ticks_elapsed": int(sim_ticks_elapsed),
    }
    deduped = deduplicate_findings(normalized)
    if deduped:
        report["findings"] = deduped
    if evidence_manifest is not None:
        report["evidence_manifest"] = normalize_evidence_ref(evidence_manifest)
    return report


def render_markdown(
    report: dict[str, Any],
    *,
    think_intervals: Sequence[dict[str, Any]] = (),
) -> str:
    """将脱敏后的 FeedbackReport 渲染为可读 Markdown 摘要。"""
    findings = report.get("findings", [])
    lines = [
        f"# 试玩反馈报告：{report['mission_id']}",
        "",
        f"- 玩家画像：`{report['persona_id']}`",
        f"- 运行模式：`{report['profile']}`",
        f"- 时钟模式：`{report['clock_mode']}`",
        f"- 任务完成：{'是' if report['completed'] else '否'}",
        f"- 执行步数：{report.get('steps_taken', 0)} · 模拟拍数：{report.get('sim_ticks_elapsed', 0)}",
    ]
    if report.get("evidence_manifest"):
        lines.append(f"- 证据清单：`{report['evidence_manifest']}`")
    if think_intervals:
        total_ms = sum(int(item.get("duration_ms", 0)) for item in think_intervals)
        lines.append(f"- 模型思考间隔：{len(think_intervals)} 次（累计 {total_ms} ms，仅用于区分模型延迟）")
    lines.extend(["", "## 总结", "", report["summary"], "", f"## 发现问题（{len(findings)} 条）", ""])
    if not findings:
        lines.append("本次试玩未记录新问题。")
        return "\n".join(lines) + "\n"
    ordered = sorted(findings, key=lambda f: SEVERITY_ORDER.get(f["severity"], 99))
    for item in ordered:
        lines.append(f"### [{item['severity']}] [{item['category']}] {item['title']}")
        lines.append(f"- 指纹：`{item['fingerprint']}`")
        lines.append(f"- 说明：{item['summary']}")
        if item.get("location") is not None:
            lines.append(f"- 坐标：`{item['location']}`")
        if item.get("repro_steps"):
            lines.append("- 复现步骤：")
            for idx, step in enumerate(item["repro_steps"], 1):
                lines.append(f"  {idx}. {step}")
        if item.get("evidence_refs"):
            refs = "、".join(f"`{ref}`" for ref in item["evidence_refs"])
            lines.append(f"- 证据：{refs}")
        lines.append("")
    return "\n".join(lines)


def build_triage_draft(
    report: dict[str, Any],
    *,
    parent_issue: str | None = None,
    think_intervals: Sequence[dict[str, Any]] = (),
) -> dict[str, Any]:
    """生成仅供维护者审阅的分诊草稿载荷；绝不自动调用发单接口。"""
    findings = report.get("findings", [])
    categories = sorted({f["category"] for f in findings})
    labels = ["playtest", "draft"] + [f"cat:{cat}" for cat in categories]
    body = render_markdown(report, think_intervals=think_intervals)
    if parent_issue:
        body += f"\nRefs {parent_issue}\n"
    return {
        "draft_only": True,
        "auto_submit": False,
        "requires_maintainer_review": True,
        "title": f"试玩反馈草稿：{report['mission_id']}（{report['persona_id']}）",
        "labels": labels,
        "fingerprints": [f["fingerprint"] for f in findings],
        "parent_issue": parent_issue,
        "body": body,
    }


def write_report_bundle(
    out_dir: Path,
    report: dict[str, Any],
    *,
    parent_issue: str | None = None,
    think_intervals: Sequence[dict[str, Any]] = (),
) -> dict[str, Path]:
    """仅向本地目录写入 JSON、Markdown 与分诊草稿文件。"""
    out_dir.mkdir(parents=True, exist_ok=True)
    json_path = out_dir / "report.json"
    md_path = out_dir / "report.md"
    draft_path = out_dir / "triage_draft.json"
    json_path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    md_path.write_text(render_markdown(report, think_intervals=think_intervals), encoding="utf-8")
    draft = build_triage_draft(report, parent_issue=parent_issue, think_intervals=think_intervals)
    draft_path.write_text(json.dumps(draft, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return {"json": json_path, "markdown": md_path, "draft": draft_path}


def main(argv: Sequence[str] | None = None) -> int:
    """命令行入口：从输入 JSON 生成本地反馈报告与分诊草稿。"""
    parser = argparse.ArgumentParser(description="真实玩家试玩报告生成器（仅草稿，不发单）")
    parser.add_argument("--input", type=Path, required=True, help="原始报告输入 JSON")
    parser.add_argument("--out-dir", type=Path, required=True, help="本地输出目录")
    parser.add_argument("--parent-issue", default=None, help="可选关联父单（如 #3638）")
    args = parser.parse_args(argv)
    raw = json.loads(args.input.read_text(encoding="utf-8"))
    report = build_feedback_report(**raw)
    paths = write_report_bundle(args.out_dir, report, parent_issue=args.parent_issue)
    print(json.dumps({k: str(v) for k, v in paths.items()}, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
