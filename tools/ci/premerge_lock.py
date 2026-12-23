"""tools/premerge.py 的跨 worktree 共享路径、队列锁与构建环境辅助。"""

from contextlib import contextmanager
from datetime import datetime, timezone
import errno
import json
import os
from pathlib import Path
import subprocess
import time

try:
    import fcntl
except ImportError:  # 非 POSIX 平台
    fcntl = None

try:
    import msvcrt
except ImportError:
    msvcrt = None


def shared_paths(repo_root: Path) -> tuple[Path, Path]:
    """解析共享 git 目录与主仓根目录，使所有 linked worktree 共享同一锁与缓存。"""
    root = repo_root.resolve()
    try:
        done = subprocess.run(
            ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
            cwd=root,
            capture_output=True,
            text=True,
        )
    except OSError:
        return (root / ".git").resolve(), root
    raw = done.stdout.strip()
    if done.returncode != 0 or not raw:
        return (root / ".git").resolve(), root
    common_git = Path(raw).resolve()
    shared_root = common_git.parent if common_git.name == ".git" else root
    return common_git, shared_root


def _holder_summary(fh) -> str:
    try:
        fh.seek(0)
        raw = fh.read().strip()
    except OSError:
        return "未知"
    if not raw:
        return "未知"
    try:
        data = json.loads(raw)
    except ValueError:
        return raw
    if not isinstance(data, dict):
        return raw
    parts = [f"{k}={data[k]}" for k in ("pid", "pr", "mode", "started") if k in data]
    if "pr" in data:
        parts = [f"pr=#{data['pr']}" if p.startswith("pr=") else p for p in parts]
    return " ".join(parts) if parts else raw


def _write_holder(fh, pr_number: int, merging: bool) -> None:
    info = {
        "pid": os.getpid(),
        "pr": pr_number,
        "mode": "merge" if merging else "check",
        "started": datetime.now(timezone.utc).isoformat(timespec="seconds"),
    }
    fh.seek(0)
    fh.truncate()
    fh.write(json.dumps(info, ensure_ascii=False) + "\n")
    fh.flush()


def _notify_wait(fh) -> None:
    print(f"已有其他 premerge 正在运行（{_holder_summary(fh)}），排队等待...", flush=True)


def _acquire(fh) -> bool:
    if fcntl is not None:
        try:
            fcntl.flock(fh.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            _notify_wait(fh)
            fcntl.flock(fh.fileno(), fcntl.LOCK_EX)
        return True
    if msvcrt is not None:
        notified = False
        while True:
            try:
                fh.seek(0)
                msvcrt.locking(fh.fileno(), msvcrt.LK_NBLCK, 1)
                return True
            except OSError as exc:
                if exc.errno not in (errno.EACCES, errno.EAGAIN, errno.EDEADLK):
                    raise
                if not notified:
                    _notify_wait(fh)
                    notified = True
                time.sleep(0.2)
    return False


def _release(fh) -> None:
    if fcntl is not None:
        fcntl.flock(fh.fileno(), fcntl.LOCK_UN)
    elif msvcrt is not None:
        fh.seek(0)
        msvcrt.locking(fh.fileno(), msvcrt.LK_UNLCK, 1)


@contextmanager
def queue_lock(common_git: Path, pr_number: int, merging: bool):
    """在共享 git 目录下串行化 premerge 运行；绝不 unlink 锁文件以免产生竞态。"""
    lock_path = common_git / "premerge.lock"
    lock_path.parent.mkdir(parents=True, exist_ok=True)
    with open(lock_path, "a+", encoding="utf-8") as fh:
        acquired = False
        try:
            acquired = _acquire(fh)
            _write_holder(fh, pr_number, merging)
            yield lock_path
        finally:
            if acquired:
                _release(fh)


def cargo_env(shared_root: Path, folder: str, base_env=None) -> dict[str, str]:
    """构造共享 target 目录的 Cargo 环境变量；仅在未显式指定时透传 PREMERGE_CARGO_JOBS。"""
    env = dict(os.environ if base_env is None else base_env)
    env["CARGO_TARGET_DIR"] = str(shared_root / folder / "target")
    env["CARGO_TERM_COLOR"] = "never"
    jobs = env.get("PREMERGE_CARGO_JOBS", "").strip()
    if jobs and not env.get("CARGO_BUILD_JOBS", "").strip():
        env["CARGO_BUILD_JOBS"] = jobs
    return env
