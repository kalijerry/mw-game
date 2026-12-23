#!/usr/bin/env python3
"""众包站点合入门禁封装：强制走主仓队列锁入口、探测锁态与运行中进程并注入核数提速。"""

import argparse, json, os, re, subprocess, sys
from pathlib import Path

try:
    import fcntl
except ImportError:  # 非 POSIX 平台
    fcntl = None

BUSY_EXIT_CODE = 75
_PREMERGE_RE = re.compile(r"(?:^|[/\s])premerge\.py(?:\s|$)")
_GREP_BINS = {"grep", "egrep", "fgrep", "rg"}


def _git_out(args: list[str], cwd: Path) -> str | None:
    try:
        done = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)
    except OSError:
        return None
    out = done.stdout.strip()
    return out if done.returncode == 0 and out else None


def main_repo_paths(cwd: str | Path | None = None) -> tuple[Path, Path]:
    """解析共享 .git 目录与主仓根目录，确保 linked worktree 也定位到主仓。"""
    start = Path.cwd().resolve() if cwd is None else Path(cwd).resolve()
    raw_common = _git_out(["rev-parse", "--path-format=absolute", "--git-common-dir"], start)
    if not raw_common:
        raw_top = _git_out(["rev-parse", "--show-toplevel"], start)
        root = Path(raw_top).resolve() if raw_top else start
        return (root / ".git").resolve(), root
    common_git = Path(raw_common).resolve()
    if common_git.name == ".git":
        return common_git, common_git.parent
    raw_top = _git_out(["rev-parse", "--show-toplevel"], start)
    return common_git, (Path(raw_top).resolve() if raw_top else start)


def _parse_holder(raw: str) -> dict | str | None:
    text = raw.strip()
    if not text:
        return None
    try:
        data = json.loads(text)
    except ValueError:
        return text
    return data if isinstance(data, dict) else text


def probe_lock(common_git: str | Path) -> dict:
    """只读探测共享 premerge.lock 是否被占用，绝不 unlink 或改写锁文件。"""
    lock_path = Path(common_git) / "premerge.lock"
    if not lock_path.is_file():
        return {"locked": False, "lock_path": str(lock_path), "holder": None}
    holder: dict | str | None = None
    locked = False
    try:
        with open(lock_path, "r", encoding="utf-8", errors="replace") as fh:
            holder = _parse_holder(fh.read())
            if fcntl is not None:
                try:
                    fcntl.flock(fh.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                except BlockingIOError:
                    locked = True
                else:
                    fcntl.flock(fh.fileno(), fcntl.LOCK_UN)
    except OSError:
        return {"locked": False, "lock_path": str(lock_path), "holder": holder}
    return {"locked": locked, "lock_path": str(lock_path), "holder": holder}


def list_live_premerge_procs() -> list[dict]:
    """只读列出本机当前正在运行 premerge.py 的进程，过滤自身与 grep。"""
    try:
        done = subprocess.run(["ps", "-eo", "pid,etime,command"], capture_output=True, text=True)
    except OSError:
        return []
    if done.returncode != 0:
        return []
    my_pid, procs = os.getpid(), []
    for line in done.stdout.splitlines():
        parts = line.strip().split(None, 2)
        if len(parts) < 3 or not parts[0].isdigit():
            continue
        pid, etime, cmd = int(parts[0]), parts[1], parts[2]
        if pid == my_pid or any(Path(t).name in _GREP_BINS for t in cmd.split()[:2]):
            continue
        if _PREMERGE_RE.search(cmd):
            procs.append({"pid": pid, "etime": etime, "command": cmd})
    return procs


def _has_lock_support(main_root: Path) -> bool:
    return (main_root / "tools" / "ci" / "premerge_lock.py").is_file()

def _maybe_sync_main(main_root: Path) -> None:
    branch = _git_out(["branch", "--show-current"], main_root)
    if branch != "main" or _git_out(["status", "--porcelain"], main_root) is not None:
        print(f"告警：主仓 {main_root} 不在干净的 main 分支（当前={branch or '游离'}），跳过自动同步。", file=sys.stderr)
        return
    try:
        done = subprocess.run(["git", "-C", str(main_root), "pull", "--ff-only", "origin", "main"], capture_output=True, text=True)
        if done.returncode != 0:
            print(f"告警：主仓自动同步失败：{(done.stderr or done.stdout).strip()}", file=sys.stderr)
    except OSError as exc:
        print(f"告警：主仓自动同步失败：{exc}", file=sys.stderr)

def _format_holder(holder: dict | str | None) -> str:
    if isinstance(holder, dict):
        return " ".join(f"{k}={holder[k]}" for k in ("pid", "pr", "mode", "started") if k in holder) or json.dumps(holder, ensure_ascii=False)
    return str(holder) if holder else "未知"

def _print_busy(lock: dict, procs: list[dict]) -> None:
    print("合入通道忙，本次不叠跑（退出码 75）：", file=sys.stderr)
    if lock.get("locked"):
        print(f"- 锁占用：{lock['lock_path']}（{_format_holder(lock.get('holder'))}）", file=sys.stderr)
    for proc in procs:
        print(f"- 活跃进程：pid={proc['pid']} etime={proc['etime']} {proc['command']}", file=sys.stderr)


def cmd_status(args: argparse.Namespace) -> int:
    common_git, main_root = main_repo_paths()
    lock, procs = probe_lock(common_git), list_live_premerge_procs()
    payload = {"main_root": str(main_root), "has_lock_support": _has_lock_support(main_root), "lock": lock, "live_premerge_procs": procs}
    if args.format == "json":
        print(json.dumps(payload, ensure_ascii=False, indent=2))
        return 0
    lock_desc = f"占用（{_format_holder(lock['holder'])}）" if lock["locked"] else "空闲"
    print(f"主仓根目录：{payload['main_root']}\n主仓队列锁支持：{'是' if payload['has_lock_support'] else '否'}")
    print(f"锁态（{lock['lock_path']}）：{lock_desc}\n活跃 premerge.py 进程：{len(procs)}")
    for proc in procs:
        print(f"  - pid={proc['pid']} etime={proc['etime']} {proc['command']}")
    return 0


def cmd_merge(args: argparse.Namespace) -> int:
    common_git, main_root = main_repo_paths()
    if not _has_lock_support(main_root):
        if not args.no_sync_main:
            _maybe_sync_main(main_root)
        if not _has_lock_support(main_root):
            print(f"告警：主仓 {main_root} 仍缺少 tools/ci/premerge_lock.py，请及时升级主仓。", file=sys.stderr)
    script = main_root / "tools" / "premerge.py"
    if not script.is_file():
        print(f"错误：主仓缺少合入门禁入口 {script}", file=sys.stderr)
        return 2
    if args.no_wait:
        lock, procs = probe_lock(common_git), list_live_premerge_procs()
        if lock["locked"] or procs:
            _print_busy(lock, procs)
            return BUSY_EXIT_CODE
    env = os.environ.copy()
    if not env.get("CARGO_BUILD_JOBS", "").strip():
        env["PREMERGE_CARGO_JOBS"] = str(args.jobs)
    extra = [item for name in args.known_red for item in ("--known-red", name)]
    return subprocess.run([sys.executable, "-B", str(script), str(args.pr), "--merge", *extra], cwd=main_root, env=env).returncode


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    p_status = sub.add_parser("status", help="探测主仓队列锁与活跃 premerge.py 进程")
    p_status.add_argument("--format", choices=("json", "text"), default="text")
    p_status.set_defaults(func=cmd_status)
    p_merge = sub.add_parser("merge", help="强制通过主仓 tools/premerge.py 执行合入")
    p_merge.add_argument("pr", type=int, help="PR 号")
    p_merge.add_argument("--jobs", type=int, default=10, help="默认 PREMERGE_CARGO_JOBS")
    p_merge.add_argument("--no-wait", action="store_true", help="通道忙时立即返回 75")
    p_merge.add_argument("--known-red", action="append", default=[], metavar="检查名")
    p_merge.add_argument("--no-sync-main", action="store_true", help="缺锁支持时不自动同步主仓")
    p_merge.set_defaults(func=cmd_merge)
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
