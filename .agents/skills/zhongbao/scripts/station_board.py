#!/usr/bin/env python3
"""众包站点台账工具：维护骑手分配、订单状态、返工次数与站务看板。"""

import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import sys
import tempfile

ACTIVE_STATUSES = {"ASSIGNED", "DEVELOPING", "REWORK", "REVIEWING", "WAITING_CI", "READY_MERGE"}
ALL_STATUSES = ACTIVE_STATUSES | {"SPECIAL", "MERGED", "CLOSED", "DROPPED"}


def now_iso():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def load_state(path):
    p = Path(path)
    if not p.is_file():
        sys.exit(f"台账文件不存在：{p}（请先运行 init）")
    return json.loads(p.read_text(encoding="utf-8"))


def save_state(path, state):
    p = Path(path)
    p.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=p.parent, prefix=f".{p.name}.", delete=False) as tf:
        tf.write(json.dumps(state, ensure_ascii=False, indent=2) + "\n")
        tmp = Path(tf.name)
    tmp.replace(p)


def md_cell(value):
    return str(value or "-").replace("\r", " ").replace("\n", " ").replace("|", r"\|")


def new_order(issue, title="", rider="", status="SPECIAL", note=""):
    return {
        "issue": issue, "title": title, "rider": rider, "reviewer": "", "pr": None,
        "status": status, "retries": 0, "sha": "", "note": note, "updated_at": now_iso(),
    }


def cmd_init(args):
    if args.max_riders < 1:
        sys.exit("max-riders 必须 >= 1")
    p = Path(args.state)
    if p.is_file() and not args.force:
        print(json.dumps({"initialized": False, "state": str(p), "orders": len(load_state(p)["orders"])}, ensure_ascii=False))
        return 0
    state = {"max_riders": args.max_riders, "claim_label": args.claim_label,
             "paused": False, "updated_at": now_iso(), "orders": {}}
    save_state(p, state)
    print(json.dumps({"initialized": True, "state": str(p)}, ensure_ascii=False))
    return 0


def cmd_assign(args):
    state = load_state(args.state)
    key = str(args.issue)
    prev = state["orders"].get(key, {})
    order = new_order(args.issue, args.title or prev.get("title", ""), args.rider, "ASSIGNED", args.note or prev.get("note", ""))
    order.update(pr=prev.get("pr"), retries=prev.get("retries", 0), sha=prev.get("sha", ""))
    state["orders"][key] = order
    state["updated_at"] = now_iso()
    save_state(args.state, state)
    print(json.dumps(order, ensure_ascii=False))
    return 0


def cmd_update(args):
    state = load_state(args.state)
    key = str(args.issue)
    order = state["orders"].setdefault(key, new_order(args.issue, args.title or "", args.rider or ""))
    for field in ("status", "title", "rider", "reviewer", "pr", "sha", "note"):
        val = getattr(args, field)
        if val is not None:
            order[field] = val
    if args.inc_retry:
        order["retries"] = int(order.get("retries", 0)) + 1
    order["updated_at"] = state["updated_at"] = now_iso()
    save_state(args.state, state)
    print(json.dumps(order, ensure_ascii=False))
    return 0


def cmd_config(args):
    state = load_state(args.state)
    if args.max_riders is not None:
        if args.max_riders < 1:
            sys.exit("max-riders 必须 >= 1")
        state["max_riders"] = args.max_riders
    if args.claim_label is not None:
        state["claim_label"] = args.claim_label
    if args.paused is not None:
        state["paused"] = args.paused == "true"
    state["updated_at"] = now_iso()
    save_state(args.state, state)
    print(json.dumps({k: state[k] for k in ("max_riders", "claim_label", "paused")}, ensure_ascii=False))
    return 0


def cmd_show(args):
    state = load_state(args.state)
    if args.format == "json":
        print(json.dumps(state, ensure_ascii=False, indent=2))
        return 0
    orders = sorted(state["orders"].values(), key=lambda x: x["issue"])
    active = [o for o in orders if o["status"] in ACTIVE_STATUSES]
    special = [o for o in orders if o["status"] == "SPECIAL"]
    merged = [o for o in orders if o["status"] == "MERGED"]
    pause_text = "暂停派新单" if state.get("paused") else "自动派单中"
    print(f"## 众包站点看板（{pause_text} · 认领标签 {state['claim_label']}）")
    print(f"在跑/待合入：{len(active)}/{state['max_riders']} · 特殊处理挂起：{len(special)} · 已完单合入：{len(merged)}\n")
    for heading, rows in (("在跑与待合入", active), ("特殊处理挂起", special), ("已完单（最近 10 单）", merged[-10:])):
        print(f"### {heading}")
        if not rows:
            print("- 无\n")
            continue
        print("| Issue | 状态 | 骑手 | 复核 | PR | 返工 | 备注 |\n| :--- | :--- | :--- | :--- | :--- | :---: | :--- |")
        for o in rows:
            pr_txt = f"#{o['pr']}" if o.get("pr") else "-"
            print(f"| #{o['issue']} | {o['status']} | {md_cell(o.get('rider'))} | {md_cell(o.get('reviewer'))} | {pr_txt} | {o.get('retries', 0)} | {md_cell(o.get('note'))} |")
        print()
    return 0


def main():
    parser = argparse.ArgumentParser(description="众包站点台账工具")
    sub = parser.add_subparsers(dest="cmd", required=True)
    p_init = sub.add_parser("init", help="初始化台账 JSON")
    p_init.add_argument("--state", required=True)
    p_init.add_argument("--max-riders", type=int, default=3)
    p_init.add_argument("--claim-label", default="HOTXIANG")
    p_init.add_argument("--force", action="store_true")
    p_init.set_defaults(func=cmd_init)

    p_assign = sub.add_parser("assign", help="登记派单")
    p_assign.add_argument("--state", required=True)
    p_assign.add_argument("--issue", type=int, required=True)
    p_assign.add_argument("--rider", required=True)
    p_assign.add_argument("--title", default="")
    p_assign.add_argument("--note", default="")
    p_assign.set_defaults(func=cmd_assign)

    p_upd = sub.add_parser("update", help="更新订单状态")
    p_upd.add_argument("--state", required=True)
    p_upd.add_argument("--issue", type=int, required=True)
    p_upd.add_argument("--status", choices=sorted(ALL_STATUSES))
    for opt in ("--title", "--rider", "--reviewer", "--sha", "--note"):
        p_upd.add_argument(opt)
    p_upd.add_argument("--pr", type=int)
    p_upd.add_argument("--inc-retry", action="store_true")
    p_upd.set_defaults(func=cmd_update)

    p_cfg = sub.add_parser("config", help="调整站点运行参数")
    p_cfg.add_argument("--state", required=True)
    p_cfg.add_argument("--max-riders", type=int)
    p_cfg.add_argument("--claim-label")
    p_cfg.add_argument("--paused", choices=("true", "false"))
    p_cfg.set_defaults(func=cmd_config)

    p_show = sub.add_parser("show", help="查看站务看板")
    p_show.add_argument("--state", required=True)
    p_show.add_argument("--format", choices=("table", "json"), default="table")
    p_show.set_defaults(func=cmd_show)
    args = parser.parse_args()
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
