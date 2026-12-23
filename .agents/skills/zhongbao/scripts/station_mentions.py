#!/usr/bin/env python3
"""众包站点 @提及工具：四源扫描、去重台账、安全回复与状态查询。"""

import argparse
from datetime import datetime, timedelta, timezone
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ALL_STATUSES = ("replied", "dispatched", "queued", "escalated", "ignored", "already_replied")
REPLY_STATUSES = ("replied", "dispatched", "queued")
FENCE_RE = re.compile(r"```[\s\S]*?```")
QUOTE_RE = re.compile(r"^[ \t]*>.*$", re.MULTILINE)


def now_iso():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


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


def self_login(explicit=""):
    if explicit:
        return explicit.strip()
    done = run_cmd("gh", "api", "user", "--jq", ".login", check=False)
    return done.stdout.strip() if done.returncode == 0 else ""


def resolve_state(args, repo):
    return Path(args.state) if args.state else (
        Path.home() / ".gemini" / "antigravity" / "scratch" / f"zhongbao-mentions-{repo.replace('/', '-')}.json"
    )


def load_state(path, repo, login):
    p = Path(path)
    if not p.is_file():
        return {"repo": repo, "login": login, "updated_at": "", "handled": {}}
    data = json.loads(p.read_text(encoding="utf-8"))
    for k, v in (("repo", repo), ("login", login), ("handled", {})):
        data.setdefault(k, v)
    return data


def save_state(path, state):
    p = Path(path)
    p.parent.mkdir(parents=True, exist_ok=True)
    state["updated_at"] = now_iso()
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=p.parent, prefix=f".{p.name}.", delete=False) as tf:
        tf.write(json.dumps(state, ensure_ascii=False, indent=2) + "\n")
        tmp = Path(tf.name)
    tmp.replace(p)


def record_entry(state_path, state, key, status, issue, note, reply_url):
    entry = {"status": status, "issue": issue, "note": note, "reply_url": reply_url, "handled_at": now_iso()}
    state["handled"][key] = entry
    save_state(state_path, state)
    return entry


def strip_non_mention_text(text):
    return QUOTE_RE.sub("", FENCE_RE.sub("", text or ""))


def has_mention(text, login):
    if not login:
        return False
    pattern = rf"(?:^|[^A-Za-z0-9_-])@{re.escape(login)}(?![A-Za-z0-9_-])"
    return re.search(pattern, strip_non_mention_text(text), re.IGNORECASE) is not None


def api_json(endpoint):
    return json.loads(run_cmd("gh", "api", endpoint).stdout)


def api_pages(endpoint, max_pages, per_page=100):
    sep, rows = ("&" if "?" in endpoint else "?"), []
    for page in range(1, max_pages + 1):
        batch = api_json(f"{endpoint}{sep}page={page}")
        if not isinstance(batch, list) or not batch:
            break
        rows.extend(batch)
        if len(batch) < per_page:
            break
    return rows


def issue_meta(it):
    return {"title": it.get("title", ""), "state": it.get("state", ""), "is_pr": "pull_request" in it,
            "labels": [lb["name"] for lb in it.get("labels") or []], "issue_url": it.get("html_url", "")}


def make_mention(key, kind, issue, author, created_at, updated_at, url, body):
    text = body or ""
    return {"mention_key": key, "kind": kind, "issue": issue, "author": author,
            "created_at": created_at or "", "updated_at": updated_at or created_at or "",
            "url": url or "", "excerpt": " ".join(text.split())[:160], "body": text[:2000]}


def tail_num(url):
    return int(url.rstrip("/").rsplit("/", 1)[-1])


def collect_mentions(repo, login, since, max_pages):
    login_l, mentions, cache = login.lower(), {}, {}
    def other(obj):
        u = ((obj.get("user") or {}).get("login") or "").strip()
        return u if u and u.lower() != login_l else ""
    for c in api_pages(f"repos/{repo}/issues/comments?since={since}&sort=updated&direction=desc&per_page=100", max_pages):
        if (author := other(c)) and has_mention(c.get("body"), login) and c.get("issue_url"):
            k = f"comment:{c['id']}"
            mentions[k] = make_mention(k, "issue_comment", tail_num(c["issue_url"]), author, c.get("created_at"), c.get("updated_at"), c.get("html_url"), c.get("body"))
    for it in api_pages(f"repos/{repo}/issues?state=all&since={since}&sort=updated&direction=desc&per_page=100", max_pages):
        num = it["number"]
        cache[num] = issue_meta(it)
        if (author := other(it)) and has_mention(it.get("body"), login):
            k = f"body:{num}"
            mentions[k] = make_mention(k, "pr_body" if "pull_request" in it else "issue_body", num, author, it.get("created_at"), it.get("updated_at"), it.get("html_url"), it.get("body"))
    for rc in api_pages(f"repos/{repo}/pulls/comments?since={since}&sort=updated&direction=desc&per_page=100", max_pages):
        if (author := other(rc)) and has_mention(rc.get("body"), login) and rc.get("pull_request_url"):
            k = f"review_comment:{rc['id']}"
            mentions[k] = make_mention(k, "pr_review_comment", tail_num(rc["pull_request_url"]), author, rc.get("created_at"), rc.get("updated_at"), rc.get("html_url"), rc.get("body"))
    pr_nums = {tail_num(n["subject"]["url"]) for n in api_pages(f"repos/{repo}/notifications?all=true&since={since}&per_page=50", max_pages, per_page=50)
               if n.get("reason") in ("mention", "team_mention") and (n.get("subject") or {}).get("type") == "PullRequest" and (n.get("subject") or {}).get("url")}
    for num in sorted(pr_nums):
        for rv in api_pages(f"repos/{repo}/pulls/{num}/reviews?per_page=100", max_pages):
            sub = rv.get("submitted_at") or ""
            if (author := other(rv)) and sub >= since and has_mention(rv.get("body"), login):
                k = f"review:{rv['id']}"
                mentions[k] = make_mention(k, "pr_review", num, author, sub, sub, rv.get("html_url"), rv.get("body"))
    return list(mentions.values()), cache


def classify_mentions(repo, login, mentions, cache, handled, max_pages, include_replied=False):
    login_l, latest_self = login.lower(), {}
    for num in sorted({m["issue"] for m in mentions} - set(cache)):
        cache[num] = issue_meta(api_json(f"repos/{repo}/issues/{num}"))
    for num in sorted({m["issue"] for m in mentions if m["mention_key"] not in handled}):
        times = [c.get("created_at") or "" for c in api_pages(f"repos/{repo}/issues/{num}/comments?per_page=100", max_pages)
                 if ((c.get("user") or {}).get("login") or "").lower() == login_l]
        if times:
            latest_self[num] = max(times)
    pending, queued, escalated, already, handled_count = [], [], [], [], 0
    for m in mentions:
        meta = cache.get(m["issue"], {})
        row = {**m, "title": meta.get("title", ""), "issue_state": meta.get("state", ""),
               "labels": meta.get("labels", []), "is_pr": meta.get("is_pr", False), "issue_url": meta.get("issue_url", "")}
        key = row["mention_key"]
        if key in handled:
            rec = handled[key]
            status = rec.get("status", "")
            row.update(status=status, note=rec.get("note", ""), handled_at=rec.get("handled_at", ""), reply_url=rec.get("reply_url", ""))
            if status in ("escalated", "queued"):
                (escalated if status == "escalated" else queued).append(row)
            else:
                handled_count += 1
        elif latest_self.get(row["issue"], "") > row["created_at"] and not include_replied:
            row["replied_at"] = latest_self[row["issue"]]
            already.append(row)
        else:
            pending.append(row)
    for group in (pending, queued, escalated, already):
        group.sort(key=lambda x: (x["created_at"], x["issue"], x["mention_key"]))
    return {"pending_mentions": pending, "queued_mentions": queued, "escalated_mentions": escalated,
            "already_replied": already, "handled_count": handled_count}


def cmd_scan(args):
    repo, login = repo_name(), self_login(args.self_login)
    if not login:
        sys.exit("无法获取当前远端登录名（请传入 --self-login）")
    state_path = resolve_state(args, repo)
    since = (datetime.now(timezone.utc) - timedelta(hours=args.since_hours)).strftime("%Y-%m-%dT%H:%M:%SZ")
    mentions, cache = collect_mentions(repo, login, since, args.max_pages)
    res = {"repo": repo, "login": login, "state_file": str(state_path), "since": since}
    res.update(classify_mentions(repo, login, mentions, cache, load_state(state_path, repo, login)["handled"], args.max_pages, args.include_replied))
    if args.format == "table":
        print(f"## @提及扫描（待处理 {len(res['pending_mentions'])} · 已排队 {len(res['queued_mentions'])} · "
              f"待人工确认 {len(res['escalated_mentions'])} · 已有后续回复 {len(res['already_replied'])} · 已完结 {res['handled_count']}）")
        for heading, key in (("待处理提及", "pending_mentions"), ("已排队待接单", "queued_mentions"), ("待人工确认", "escalated_mentions")):
            print(f"\n### {heading}\n" + ("\n".join(f"- [{r['mention_key']}] #{r['issue']} ({r['author']} @ {r['created_at']}) {r['excerpt']}" for r in res[key]) or "- 无"))
        return 0
    print(json.dumps(res, ensure_ascii=False, indent=2))
    return 0


def cmd_ack(args):
    repo, login = repo_name(), self_login(args.self_login)
    state_path = resolve_state(args, repo)
    entry = record_entry(state_path, load_state(state_path, repo, login), args.mention_key, args.status, args.issue, args.note, args.reply_url)
    print(json.dumps({"mention_key": args.mention_key, **entry}, ensure_ascii=False))
    return 0


def cmd_reply(args):
    repo, login = repo_name(), self_login(args.self_login)
    state_path = resolve_state(args, repo)
    state = load_state(state_path, repo, login)
    prev = state["handled"].get(args.mention_key)
    if prev and prev.get("status") in REPLY_STATUSES and not args.force:
        sys.exit(f"拒绝重复回复：{args.mention_key} 已记录状态 {prev['status']}（如需重发请加 --force）")
    body = args.body if args.body is not None else (sys.stdin.read() if args.body_file == "-" else Path(args.body_file).read_text(encoding="utf-8"))
    if not body.strip():
        sys.exit("回复正文不能为空")
    checker = repo_root() / "tools" / "check_names.py"
    if checker.is_file():
        done = run_cmd(sys.executable, "-B", str(checker), "--stdin", input_text=body, check=False)
        if done.returncode != 0:
            sys.exit(f"命名检查未通过：\n{(done.stderr or done.stdout).strip()}")
    if args.dry_run:
        print(json.dumps({"dry_run": True, "mention_key": args.mention_key, "issue": args.issue, "status": args.status, "length": len(body)}, ensure_ascii=False))
        return 0
    reply_url = run_cmd("gh", "issue", "comment", str(args.issue), "--body-file", "-", input_text=body).stdout.strip()
    entry = record_entry(state_path, state, args.mention_key, args.status, args.issue, args.note, reply_url)
    print(json.dumps({"replied": True, "mention_key": args.mention_key, **entry}, ensure_ascii=False))
    return 0


def cmd_list(args):
    repo, login = repo_name(), self_login(args.self_login)
    handled = load_state(resolve_state(args, repo), repo, login)["handled"]
    rows = sorted(({"mention_key": k, **v} for k, v in handled.items() if not args.status or v.get("status") == args.status),
                  key=lambda x: (x.get("handled_at", ""), x["mention_key"]))
    if args.format == "json":
        print(json.dumps(rows, ensure_ascii=False, indent=2))
        return 0
    print("| Key | Issue | 状态 | 时间 | 备注 |\n| :--- | :---: | :--- | :--- | :--- |" if rows else "- 无记录")
    for r in rows:
        print(f"| {r['mention_key']} | #{r.get('issue') or '-'} | {r.get('status', '')} | {r.get('handled_at', '')} | {str(r.get('note') or '-').replace(chr(10), ' ').replace('|', r'\|')} |")
    return 0


def main():
    parser = argparse.ArgumentParser(description="众包站点 @提及工具")
    sub = parser.add_subparsers(dest="cmd", required=True)
    specs = (
        ("scan", "四源扫描 Issue/PR 中的 @提及", cmd_scan, [("--since-hours", dict(type=int, default=72)), ("--max-pages", dict(type=int, default=5)), ("--include-replied", dict(action="store_true")), ("--format", dict(choices=("json", "table"), default="json"))]),
        ("ack", "登记提及处理状态", cmd_ack, [("mention_key", {}), ("--status", dict(choices=ALL_STATUSES, required=True)), ("--issue", dict(type=int, default=0)), ("--note", dict(default="")), ("--reply-url", dict(default=""))]),
        ("reply", "过命名检查并防重复回复 Issue/PR 评论", cmd_reply, [("mention_key", {}), ("--issue", dict(type=int, required=True)), ("--status", dict(choices=REPLY_STATUSES, default="replied")), ("--note", dict(default="")), ("--force", dict(action="store_true")), ("--dry-run", dict(action="store_true"))]),
        ("list", "列出持久去重台账", cmd_list, [("--status", dict(choices=ALL_STATUSES)), ("--format", dict(choices=("table", "json"), default="table"))]),
    )
    for name, help_text, func, opts in specs:
        p = sub.add_parser(name, help=help_text)
        p.add_argument("--state", default="")
        p.add_argument("--self-login", default="")
        for flag, kw in opts:
            p.add_argument(flag, **kw)
        if name == "reply":
            grp = p.add_mutually_exclusive_group(required=True)
            grp.add_argument("--body")
            grp.add_argument("--body-file")
        p.set_defaults(func=func)
    args = parser.parse_args()
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
