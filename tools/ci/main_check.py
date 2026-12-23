#!/usr/bin/env python3
"""主干合入后整体编一遍一个工作区（32 位和 64 位坐标），编不过就指出从哪个提交起不过。

用法：python3 -B tools/ci/main_check.py 工作区 [--good 上次编过的提交] [--report 文件]

合并前不再默认预检（见 tools/premerge.py 的 FULL_BY_DEFAULT），两个各自通过的 PR 合起来编不过靠这里发现。
连着合入时只编最新的，所以一次失败可能隔着好几个提交：在上次编过的提交和现在之间对半查。
"""

import argparse
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import basic  # noqa: E402

ROOT = basic.ROOT
FALLBACK_DEPTH = 40


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def compiles(workspace):
    known = basic.packages(ROOT)
    todo = [["cargo", "check", "--locked", "--workspace", "--all-targets"]]
    users = basic.coord_users(known, workspace)
    if users:
        todo.append(basic.wide_command(users, known))
    for command in todo:
        print("+ " + " ".join(command), flush=True)
        if subprocess.run(command, cwd=ROOT / basic.FOLDERS[workspace]).returncode:
            return False
    return True


def first_bad(commits, good):
    """commits 从旧到新，最后一个已知不过；good(提交) 返回它编不编得过。返回第一个不过的。"""
    low, high = 0, len(commits) - 1
    while low < high:
        middle = (low + high) // 2
        if good(commits[middle]):
            low = middle + 1
        else:
            high = middle
    return commits[low]


def suspects(last_good):
    """上次编过之后的主干提交，从旧到新。没有记录就往回看固定的个数。"""
    since = last_good or git("rev-parse", f"HEAD~{FALLBACK_DEPTH}")
    return git("rev-list", "--first-parent", "--reverse", f"{since}..HEAD").split()


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("workspace", choices=basic.FOLDERS)
    parser.add_argument("--good", default="", help="上次编过的提交")
    parser.add_argument("--report", type=Path, help="编不过时把结论写进这个文件")
    args = parser.parse_args(argv)
    if compiles(args.workspace):
        return 0
    head = git("rev-parse", "HEAD")
    commits = suspects(args.good)

    def good(sha):
        git("checkout", "-q", "--detach", sha)
        print(f"回查 {git('log', '-1', '--format=%h %s')}", flush=True)
        return compiles(args.workspace)

    culprit = first_bad(commits, good) if commits else head
    line = git("log", "-1", "--format=%h %s", culprit)
    git("checkout", "-q", "--detach", head)
    text = f"主干 {args.workspace} 工作区编不过，从这个提交起：{line}"
    print(text)
    if args.report:
        args.report.write_text(text + "\n", encoding="utf-8")
    return 1


if __name__ == "__main__":
    sys.exit(main())
