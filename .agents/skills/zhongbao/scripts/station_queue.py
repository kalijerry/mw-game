#!/usr/bin/env python3
"""众包站点订单队列工具：扫描未认领 Issue、防抢单认领与查询 PR 检查状态。"""

import argparse
import ast
import json
from pathlib import Path
import re
import subprocess
import sys

GENERIC_LABELS = {
    "accessibility", "art", "bug", "content", "debug", "documentation",
    "enhancement", "good first issue", "handoff", "help wanted", "perf", "ready",
}
GENERIC_PREFIXES = (
    "cat:", "diff:", "phase:", "prio:", "ci:", "area:", "type:", "mod:", "platform:", "size:",
)
NON_ORDER_LABELS = {"overview", "duplicate", "invalid", "wontfix"}
DEFAULT_SPECIAL_LABELS = {"blocked", "question", "needs-human", "hold", "decision", "rfc", "manual"}
LINK_RE = re.compile(r"\b(?:closes|fixes|resolves|refs)\s+#(\d+)\b", re.IGNORECASE)
BRANCH_RE = re.compile(r"^[a-z]+/(\d+)(?:-|$)", re.IGNORECASE)
GOOD_CONCLUSIONS = {"success", "neutral", "skipped"}
PRIORITY_TIERS = (
    ("ci:urgent", 1), ("prio:p0", 2), ("ci:speed", 3), ("ci:fix", 4),
    ("prio:p1", 5), ("bug", 6), ("ready", 7), ("handoff", 8), ("prio:p2", 9),
)


def run_cmd(*args, input_text=None, check=True):
    done = subprocess.run(args, input=input_text, capture_output=True, text=True)
    if check and done.returncode != 0:
        raise RuntimeError(f"命令失败：{' '.join(args)}\n{(done.stderr or done.stdout).strip()}")
    return done


def repo_root():
    done = run_cmd("git", "rev-parse", "--show-toplevel", check=False)
    return Path(done.stdout.strip()) if done.returncode == 0 else Path.cwd()


def repo_name():
    url = run_cmd("git", "remote", "get-url", "origin").stdout.strip()
    return "/".join(url.rstrip("/").removesuffix(".git").replace(":", "/").split("/")[-2:])


def self_login(explicit):
    if explicit:
        return explicit.strip().lower()
    done = run_cmd("gh", "api", "user", "--jq", ".login", check=False)
    return done.stdout.strip().lower() if done.returncode == 0 else ""


def retired_checks(root):
    path = root / "tools" / "premerge.py"
    if not path.is_file():
        return set()
    try:
        tree = ast.parse(path.read_text(encoding="utf-8"))
    except (OSError, SyntaxError):
        return set()
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(
            isinstance(t, ast.Name) and t.id == "RETIRED" for t in node.targets
        ):
            try:
                return {str(v) for v in ast.literal_eval(node.value)}
            except (ValueError, TypeError):
                return set()
    return set()


def linked_issues(prs):
    mapping = {}
    for pr in prs:
        nums = {int(m) for m in LINK_RE.findall(pr.get("body") or "")}
        if m := BRANCH_RE.match(pr.get("headRefName") or ""):
            nums.add(int(m.group(1)))
        for num in nums:
            mapping.setdefault(num, []).append(pr["number"])
    return mapping


def is_generic(label_l):
    return label_l in GENERIC_LABELS or any(label_l.startswith(p) for p in GENERIC_PREFIXES)


def order_priority(labels_l, claim_l):
    if claim_l in labels_l:
        return (0, "已认领待续跑")
    for tag, rank in PRIORITY_TIERS:
        if tag in labels_l:
            return (rank, tag)
    return (10, "default")


def classify_issue(issue, pr_map, claim_l, special_labels, special_issues, me):
    num = issue["number"]
    names = [lb["name"] for lb in issue.get("labels") or []]
    names_l = {n.lower() for n in names}
    assignees = [a["login"] for a in issue.get("assignees") or []]
    other_assignees = [a for a in assignees if not me or a.lower() != me]
    non_order = sorted(n for n in names if n.lower() in NON_ORDER_LABELS)
    other_claims = sorted(
        n for n in names
        if n.lower() != claim_l and n.lower() not in NON_ORDER_LABELS
        and n.lower() not in special_labels and not is_generic(n.lower())
    )
    hit_special = sorted(n for n in names if n.lower() in special_labels)
    if num in special_issues:
        hit_special.append("manual-list")
    linked = sorted(pr_map.get(num, []))
    item = {
        "number": num, "title": issue["title"], "url": issue.get("url", ""),
        "labels": names, "linked_prs": linked, "claimed_by_self": claim_l in names_l,
    }
    checks = (
        (non_order, "skipped_non_order", f"非订单标签：{','.join(non_order)}"),
        (other_claims, "skipped_other_claimed", f"他人认领标签：{','.join(other_claims)}"),
        (other_assignees, "skipped_assigned", f"已指派他人：{','.join(other_assignees)}"),
        (linked, "in_progress_pr", f"已有 Open PR：{','.join(f'#{p}' for p in linked)}"),
        (hit_special, "special_handling", f"特殊处理：{','.join(hit_special)}"),
    )
    for hit, bucket, reason in checks:
        if hit:
            item["reason"] = reason
            return bucket, item
    item["priority"], item["priority_tag"] = order_priority(names_l, claim_l)
    return "ready_orders", item


def cmd_scan(args):
    me, claim_l = self_login(args.self_login), args.claim_label.lower()
    special_labels = DEFAULT_SPECIAL_LABELS | {s.lower() for s in args.special_label}
    issues = json.loads(run_cmd(
        "gh", "issue", "list", "--state", "open", "--limit", str(args.limit),
        "--json", "number,title,url,labels,assignees,createdAt,updatedAt",
    ).stdout)
    prs = json.loads(run_cmd(
        "gh", "pr", "list", "--state", "open", "--limit", str(args.limit),
        "--json", "number,title,headRefName,body,isDraft,url",
    ).stdout)
    for kind, rows in (("Open Issues", issues), ("Open PRs", prs)):
        if len(rows) >= args.limit:
            print(f"警告：{kind} 返回数达到上限 {args.limit}，可能存在截断（请调大 --limit）", file=sys.stderr)
    pr_map = linked_issues(prs)
    buckets = {k: [] for k in (
        "ready_orders", "special_handling", "in_progress_pr",
        "skipped_other_claimed", "skipped_assigned", "skipped_non_order",
    )}
    for issue in issues:
        bucket, item = classify_issue(issue, pr_map, claim_l, special_labels, set(args.special_issue), me)
        buckets[bucket].append(item)
    buckets["ready_orders"].sort(key=lambda x: (x["priority"], x["number"]))
    if args.format == "table":
        print(f"## 众包收单快照（待派 {len(buckets['ready_orders'])} · 特殊处理 {len(buckets['special_handling'])} · 已有PR {len(buckets['in_progress_pr'])}）")
        print(f"跳过：他人认领 {len(buckets['skipped_other_claimed'])} · 他人指派 {len(buckets['skipped_assigned'])} · 非订单 {len(buckets['skipped_non_order'])}\n")
        for label, key in (("待派普通单", "ready_orders"), ("特殊处理单", "special_handling")):
            print(f"### {label}")
            rows = buckets[key][:15]
            print("\n".join(f"- #{r['number']} [{r.get('priority_tag') or r.get('reason', '')}] {r['title']}" for r in rows) or "- 无")
            print()
        return 0
    print(json.dumps(buckets, ensure_ascii=False, indent=2))
    return 0


def ensure_label(root, name, description):
    existing = json.loads(run_cmd("gh", "label", "list", "--limit", "200", "--json", "name").stdout)
    if any(lb["name"].lower() == name.lower() for lb in existing):
        return
    checker = root / "tools" / "check_names.py"
    if checker.is_file():
        run_cmd(sys.executable, "-B", str(checker), "--stdin", input_text=f"{name}\n{description}\n")
    run_cmd("gh", "label", "create", name, "--description", description)


def cmd_claim(args):
    root, me = repo_root(), self_login(args.self_login)
    issue = json.loads(run_cmd(
        "gh", "issue", "view", str(args.issue), "--json", "number,state,title,url,labels,assignees",
    ).stdout)
    if issue.get("state") != "OPEN":
        sys.exit(f"拒绝认领：Issue #{args.issue} 当前状态为 {issue.get('state')}")
    prs = json.loads(run_cmd("gh", "pr", "list", "--state", "open", "--limit", str(args.limit), "--json", "number,headRefName,body").stdout)
    if len(prs) >= args.limit:
        print(f"警告：Open PRs 返回数达到上限 {args.limit}，关联 PR 检测可能截断（请调大 --limit）", file=sys.stderr)
    special_labels = DEFAULT_SPECIAL_LABELS | {s.lower() for s in args.special_label}
    bucket, item = classify_issue(issue, linked_issues(prs), args.label.lower(), special_labels, set(), me)
    blocked = {"skipped_non_order", "skipped_other_claimed", "skipped_assigned", "in_progress_pr"}
    if not args.allow_special:
        blocked.add("special_handling")
    if bucket in blocked:
        sys.exit(f"拒绝认领：Issue #{args.issue} {item['reason']}")
    already = item["claimed_by_self"]
    if not already:
        ensure_label(root, args.label, args.description)
        run_cmd("gh", "issue", "edit", str(args.issue), "--add-label", args.label)
    print(json.dumps({"claimed": True, "already_labeled": already, "issue": args.issue,
                      "label": args.label, "title": issue["title"], "url": issue.get("url", "")}, ensure_ascii=False))
    return 0


def cmd_pr_status(args):
    root, repo = repo_root(), repo_name()
    pr = json.loads(run_cmd(
        "gh", "pr", "view", str(args.pr),
        "--json", "number,state,isDraft,mergeable,mergeStateStatus,headRefOid,headRefName,url,mergeCommit",
    ).stdout)
    head_sha = pr.get("headRefOid") or ""
    result = {"pr": pr["number"], "state": pr["state"], "head_sha": head_sha, "url": pr.get("url", ""),
              "pending": [], "failed": [], "merge_commit": (pr.get("mergeCommit") or {}).get("oid", "")}
    if pr["state"] == "MERGED":
        result["verdict"] = "MERGED"
    elif pr["state"] != "OPEN":
        result["verdict"] = "CLOSED"
    elif pr.get("isDraft"):
        result["verdict"] = "DRAFT"
    elif pr.get("mergeable") == "CONFLICTING" or pr.get("mergeStateStatus") == "DIRTY":
        result["verdict"] = "CONFLICT"
    else:
        retired = retired_checks(root)
        runs = json.loads(run_cmd("gh", "api", f"repos/{repo}/commits/{head_sha}/check-runs?per_page=100").stdout).get("check_runs") or []
        latest = {r["name"]: r for r in sorted(runs, key=lambda x: x.get("started_at") or "")}
        pending, failed = ([] if latest else ["还没有检查"]), []
        for name, r in latest.items():
            if name.split(" (")[0] in retired:
                continue
            status, conclusion = r.get("status"), r.get("conclusion")
            if status != "completed" or conclusion is None:
                pending.append(f"{name}（{status}）")
            elif conclusion not in GOOD_CONCLUSIONS:
                failed.append(f"{name}（{conclusion}）")
        result["pending"], result["failed"] = pending, failed
        result["verdict"] = "FAILED" if failed else ("RUNNING" if pending else "GREEN")
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0


def main():
    parser = argparse.ArgumentParser(description="众包站点订单队列工具")
    sub = parser.add_subparsers(dest="cmd", required=True)
    p_scan = sub.add_parser("scan", help="扫描并分类 Open Issues")
    p_scan.add_argument("--claim-label", default="HOTXIANG")
    p_scan.add_argument("--special-label", action="append", default=[])
    p_scan.add_argument("--special-issue", type=int, action="append", default=[])
    p_scan.add_argument("--self-login", default="")
    p_scan.add_argument("--limit", type=int, default=500)
    p_scan.add_argument("--format", choices=("json", "table"), default="json")
    p_scan.set_defaults(func=cmd_scan)

    p_claim = sub.add_parser("claim", help="二次防抢单校验并打认领标签")
    p_claim.add_argument("issue", type=int)
    p_claim.add_argument("--label", default="HOTXIANG")
    p_claim.add_argument("--description", default="HOTXIANG 认领，避免重复开发")
    p_claim.add_argument("--special-label", action="append", default=[])
    p_claim.add_argument("--allow-special", action="store_true")
    p_claim.add_argument("--limit", type=int, default=500)
    p_claim.add_argument("--self-login", default="")
    p_claim.set_defaults(func=cmd_claim)

    p_pr = sub.add_parser("pr-status", help="检查 PR 合并与 CI 状态")
    p_pr.add_argument("pr", type=int)
    p_pr.set_defaults(func=cmd_pr_status)
    args = parser.parse_args()
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
