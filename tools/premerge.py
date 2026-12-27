#!/usr/bin/env python3
"""合并 PR：检查全绿、没有冲突就合。

主干开了合并队列时只送进队列并等它合入（tools/ci/queue_merge.py），下面的预检和 --full 不适用。

用法：python3 -B tools/premerge.py PR号 [--merge] [--full]

默认做完整预检：把 PR 合到此刻主干，在本机跑结构检查、废弃旧名检查、受影响工作区编译和着色器校验；
跨 worktree 排队并复用主仓缓存，只补编交叉或间接依赖的包（tools/ci/crossing.py）。开关见 FULL_BY_DEFAULT。
退出码：0 可以合；1 合起来有问题；2 现在不能合（冲突、检查没过、PR 已关、主干持续前进）；3 主干自己不过。
"""

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "ci"))

import basic  # noqa: E402
import crossing  # noqa: E402
import premerge_lock  # noqa: E402
import queue_merge  # noqa: E402
import quick_merge  # noqa: E402
import yield_gate  # noqa: E402
from quick_merge import RETIRED, not_green, split_red, unchecked  # noqa: E402,F401

ROOT = Path(__file__).resolve().parents[1]
SHARED_GIT, SHARED_ROOT = premerge_lock.shared_paths(ROOT)
TREE = SHARED_ROOT / "target" / "premerge"
MAX_ROUNDS = 6
# 开关：合并前要不要默认做完整预检。
FULL_BY_DEFAULT = True
CODE = (".rs", ".toml", ".lock", ".json", ".wgsl", ".txt")
# 三个工作区都会用到的目录和文件。
SHARED = {"crates", "apps", "assets", "fixtures", ".cargo", "Cargo.toml", "Cargo.lock"}
WORKSPACES = {"root": ".", "client": "client", "network": "network"}


def run(*args, cwd=ROOT, check=True):
    done = subprocess.run(args, cwd=cwd, capture_output=True, text=True)
    if check and done.returncode:
        sys.exit(f"命令失败：{' '.join(args)}\n{done.stderr.strip()}")
    return done


def git(*args, cwd=ROOT, check=True):
    return run("git", *args, cwd=cwd, check=check).stdout.strip()


def api(repo, path):
    return json.loads(run("gh", "api", f"repos/{repo}/{path}").stdout)


def repo_name():
    """从 origin 地址取“所有者/仓库”。"""
    parts = git("remote", "get-url", "origin").rstrip("/").removesuffix(".git").replace(":", "/").split("/")
    return "/".join(parts[-2:])


def workspaces(moved, own):
    """主干新动的文件和 PR 自己的文件合起来要查哪些工作区。PR 没动代码就不用编译；动了根就全查。"""
    sides = [[f for f in files if f.endswith(CODE)] for files in (moved, own)]
    if not sides[1]:
        return []
    names = {f.split("/", 1)[0] for f in sides[0] + sides[1]}
    if names & SHARED:
        return ["root", "client", "network"]
    # 客户端和服务端的测试互相引用，改一边也查另一边。
    return ["client", "network"] if names & {"client", "network"} else []


def shaders_touched(own):
    """PR 动了着色器。cargo check 看不出 WGSL 对不对，要单独校验。"""
    return any(f.endswith(".wgsl") for f in own)


def basic_check(names, base):
    """在合并结果上跑和 PR 基本检查同一套：改到的包的 clippy 和单元测试。"""
    for name in names:
        env = premerge_lock.cargo_env(SHARED_ROOT, WORKSPACES[name])
        for step in ("lint", "test"):
            print(f"基本检查 {name} {step}", flush=True)
            done = subprocess.run([sys.executable, "-B", "tools/ci/basic.py", name, step, "--base", base], cwd=TREE, env=env, capture_output=True, text=True)
            if done.returncode:
                print((done.stdout + done.stderr).strip()[-6000:])
                return False
    return True


def fetch(number):
    git("fetch", "-q", "origin", "refs/heads/main:refs/remotes/origin/main", f"pull/{number}/head:refs/premerge/{number}", "--force")
    return git("rev-parse", "origin/main"), git("rev-parse", f"refs/premerge/{number}")


def combine(main, head):
    """在临时工作目录里把 PR 合到主干上（冲突返回 False）。先算合并树再切换，避免改动未变文件时间。"""
    if not (TREE / ".git").exists():
        git("worktree", "prune")
        git("worktree", "add", "-q", "--detach", "--force", str(TREE), main)
    merged = run("git", "merge-tree", "--write-tree", main, head, cwd=TREE, check=False)
    if merged.returncode:
        return False
    who = ("-c", "user.name=premerge", "-c", "user.email=premerge@localhost")
    commit = git(*who, "commit-tree", merged.stdout.split()[0], "-p", main, "-p", head, "-m", "premerge", cwd=TREE)
    git("reset", "-q", "--hard", commit, cwd=TREE)
    git("clean", "-qfd", cwd=TREE)
    return True


def narrow_base(repo, head, main_sha, fork):
    """CI 编过的主干位置：分叉点，或基本检查触发时的主干，取较新的那个。"""
    since = crossing.tested_from(api(repo, f"actions/runs?head_sha={head}&per_page=100")["workflow_runs"])
    if not since:
        return fork
    at = git("rev-list", "-1", "--first-parent", f"--before={since}", main_sha)
    newer = at and run("git", "merge-base", "--is-ancestor", fork, at, check=False).returncode == 0
    return at if newer else fork


def compile_check(name, packages=None):
    """编译错误和编译警告都算不过：CI 的静态分析把警告当错误。"""
    folder = WORKSPACES[name]
    select = [a for p in packages for a in ("-p", p)] if packages else ["--workspace"]
    env = premerge_lock.cargo_env(SHARED_ROOT, folder)
    command = ["cargo", "check", *select, "--all-targets", "--locked"]
    done = subprocess.run(command, cwd=TREE / folder, env=env, capture_output=True, text=True)
    bad = done.returncode or re.search(r"^warning: (?!.*generated \d+ warning)", done.stderr, re.M)
    if bad:
        start = re.search(r"^(error|warning)", done.stderr, re.M)
        print(done.stderr[start.start() if start else 0:][:6000])
    return not bad


def shader_check():
    """校验内置着色器包，不用显卡。"""
    env = premerge_lock.cargo_env(SHARED_ROOT, "client")
    done = subprocess.run(["cargo", "test", "-q", "--locked", "-p", "mw-graphics", "--test", "builtin_shaders"], cwd=TREE / "client", env=env, capture_output=True, text=True)
    if done.returncode:
        print((done.stdout + done.stderr).strip()[-6000:])
    return not done.returncode


def examine(names, shaders=False, narrow=None):
    """narrow 是 {工作区: 包}：只编这些，空表示不用编。"""
    # 语言表这项拦的是两个 PR 各加同一个键：各自都绿，合到一起才重复。
    for tool in ("tools/check_structure.py", "tools/check_retired_names.py", "tools/check_i18n.py"):
        done = run(sys.executable, "-B", tool, cwd=TREE, check=False)
        if done.returncode:
            print((done.stdout + done.stderr).strip()[-3000:])
            return False
    for name in names if narrow is None else narrow:
        packages = None if narrow is None else narrow[name]
        print(f"编译检查 {name} 工作区" + (f"：{' '.join(packages)}" if packages else ""), flush=True)
        if not compile_check(name, packages):
            return False
    if shaders:
        print("校验内置着色器", flush=True)
        return shader_check()
    return True


def find_culprit(main_sha, names, depth=10):
    """沿主干往回查，返回第一个让主干不过的提交；查了 depth 个还不过则返回 None。"""
    history = git("log", "--first-parent", f"-{depth + 1}", "--format=%H", main_sha).splitlines()
    for newer, older in zip(history, history[1:]):
        git("reset", "-q", "--hard", older, cwd=TREE)
        print(f"回查 {older[:10]}", flush=True)
        if examine(names):
            return git("log", "-1", "--format=%h %s", newer)
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("number", type=int, help="PR 号")
    parser.add_argument("--merge", action="store_true", help="通过后立即合入")
    parser.add_argument("--known-red", action="append", default=[], metavar="检查名", help="主干上已经红、别处在修的检查：这次不拦合并（可重复）")
    parser.add_argument("--full", action="store_true", help="完整预检：本机试合到主干上再编译一遍")
    args = parser.parse_args()
    # 编译检查用不着调试信息；和 tools/ci/local.py 一致，构建脚本和过程宏两边共用。
    os.environ.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    repo = repo_name()

    pull = api(repo, f"pulls/{args.number}")
    if pull["state"] != "open":
        print("PR 不在打开状态")
        return 2
    wait = yield_gate.blocked(api, repo, args.number, pull)
    if wait:
        print(wait)
        return 2
    # 排队由托管端做，不占本机的队列锁。
    if queue_merge.enabled(api, repo):
        return queue_merge.queue(api, run, repo, args.number, pull, args.merge, args.known_red)
    with premerge_lock.queue_lock(SHARED_GIT, args.number, args.merge):
        if not (args.full or FULL_BY_DEFAULT):
            return quick_merge.quick(api, run, repo, args.number, pull, args.merge, args.known_red)
        seen = None
        for _ in range(MAX_ROUNDS):
            main_sha, head = fetch(args.number)
            if main_sha == seen:
                break
            runs = api(repo, f"commits/{head}/check-runs?per_page=100")["check_runs"]
            red, waiting = split_red(not_green(runs), args.known_red)
            if red:
                print("按别处已知的红放行：" + "、".join(red))
            if waiting:
                print("检查没有全部通过：" + "、".join(waiting))
                print(quick_merge.PUSH_HINT)
                return 2
            if not combine(main_sha, head):
                print(quick_merge.CONFLICT)
                return 2
            since = seen or git("merge-base", main_sha, head)
            moved = git("diff", "--name-only", since, main_sha).splitlines()
            own = git("diff", "--name-only", f"{main_sha}...{head}").splitlines()
            print(f"主干 {main_sha[:10]} 加 PR {head[:10]}", flush=True)
            names, shaders = workspaces(moved, own), shaders_touched(own)
            narrow = None
            if names and not red and not unchecked(runs):
                if not seen:
                    since = narrow_base(repo, head, main_sha, since)
                    moved = git("diff", "--name-only", "--no-renames", since, main_sha).splitlines()
                narrow = crossing.targets(moved, own, basic.packages(TREE), lambda f: (TREE / f).exists())
                if narrow is not None:
                    shaders = shaders and shaders_touched(moved)
                    print("只补编基本检查编不到的包" if narrow else "基本检查都编过、和主干新改动也没有交叉，不用重编", flush=True)
            if seen and not any(f.endswith(CODE) for f in moved):
                narrow, shaders = {}, False  # 上一轮之后主干只进了和编译无关的改动，编过的结果照样算数。
            passed = examine(names, shaders, narrow)
            if passed and unchecked(runs) and not basic_check(names, main_sha):
                print("合并结果的 clippy 或单元测试不过（这个提交没有跑过基本检查）")
                return 1
            if not passed:
                print("再查主干自己", flush=True)
                git("reset", "-q", "--hard", main_sha, cwd=TREE)
                if examine(names, shaders):
                    print("主干没问题，合上这个 PR 就不行了：同步主干、修好再合")
                    return 1
                print("主干自己就不过，不是这个 PR 的问题：等主干修好再合")
                culprit = find_culprit(main_sha, names)
                if culprit:
                    print(f"从这个提交起不过：{culprit}")
                return 3
            seen = main_sha
        else:
            latest_main, _ = fetch(args.number)
            if latest_main != seen:
                print(f"主干在最后一轮检查后又前进（{seen[:10] if seen else '无'} -> {latest_main[:10]}），请重新检查后再合")
                return 2
            print("主干一直在动，最后一轮之后未再前进，继续合入")

        # 预检跑得久，合之前再看一次有没有人要先走。
        wait = yield_gate.blocked(api, repo, args.number, pull)
        if wait:
            print(wait)
            return 2
        return quick_merge.finish(run, repo, args.number, head, args.merge)


if __name__ == "__main__":
    sys.exit(main())
