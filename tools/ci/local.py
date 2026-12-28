#!/usr/bin/env python3
"""推送前本机查格式，再跑和改动有关的关键集成测试。

用法：python3 -B tools/ci/local.py [--base 提交] [--list | --all]

clippy 和单元测试由 PR 的“基本检查”跑，这里不重复。格式只要几秒，先查，
范围和 PR 检查一样。测试的挑法：
改到的测试文件；改到的包里和改动同名、或引用了改动名字的测试。
每个包优先挑固定场景，再按相关度补到 LIMIT 个。全部集成测试由主干每天的完整测试覆盖，--all 只在排查它变红时用。
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

import basic

ROOT = basic.ROOT
LIMIT = 8  # 每个包按相关程度最多挑几个（改到的测试文件不占名额）。
SMALL = 6  # 包里总共就这么几个测试时全跑。
RARE = 10  # 出现在超过这么多个测试里的名字太常见，说明不了相关。
# 改动会经由这两个包进到游戏和服务端，别的包改了公开名字时也到这里找测试。
HOSTS = ("mw-play", "mw-network")
# 跨包行为不能只靠模块同名命中。路径相对仓库根目录，目录以 / 结尾。
PACK_GROUP = ("apps/mw-pack-host/src/", "crates/mw-packs/src/builtin.rs")
STATE = "network/src/authority/state.rs"
ALWAYS = (
    ("mw-factory-host", ("crates/mw-factory-host/src/plants/", "crates/mw-factory-host/src/hall_print/"),
     ("hall_print",)),
    ("mw-play", ("client/play/src/sources/", "crates/mw-content/src/topics.rs",
                 "crates/mw-content/src/survival.rs", "crates/mw-sandbox/data/themes/ruins.json",
                 "crates/mw-ruins/src/home.rs"), ("ingredient_sources", "source_book")),
    ("mw-play", PACK_GROUP + ("client/play/src/pack/enabled_ids.rs", "client/play/src/pack_manifest.rs",
                              "client/play/src/pack_manifest/"), ("pack_selection",)),
    ("mw-network", PACK_GROUP + ("network/src/authority/packs.rs",), ("authority_packs", "pack_handshake")),
    ("mw-network", ("network/src/authority/pack_wire.rs", "network/src/authority/pack_wire/",
                    "crates/mw-packs/src/server.rs", "crates/mw-packs/src/server/"), ("custom_pack_e2e",)),
    ("mw-network", (STATE, "network/src/authority/state/dim_slot.rs", "network/src/authority/dim_route.rs",
                    "network/src/authority/tick.rs"), ("live_dimension", "live_dim_factory")),
    ("mw-network", (STATE, "network/src/authority/state/shared.rs", "network/src/authority/handoff.rs",
                    "network/src/authority/handoff/", "network/src/authority/recovery.rs",
                    "network/src/authority/recovery/", "crates/mw-journal/src/"),
     ("live_journal", "save_fault_concurrent_take")),
)
PUBLIC = re.compile(r"^[+-]\s*pub(?:\([^)]*\))?\s+(?:const\s+|async\s+|unsafe\s+)*(?:fn|struct|enum|trait|const|static|type)\s+(\w+)")


def git(*args, root=ROOT):
    return subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, check=True).stdout


def changes(base, root=ROOT):
    """相对 base 的改动（含未提交和未跟踪的）。返回 (文件, 改到的公开名字)。"""
    fork = git("merge-base", base, "HEAD", root=root).strip()
    files = git("diff", "--name-only", "--no-renames", fork, root=root).splitlines()
    files += git("ls-files", "--others", "--exclude-standard", root=root).splitlines()
    lines = git("diff", "-U0", fork, "--", "*.rs", root=root).splitlines()
    return sorted(set(files)), {m[1] for m in map(PUBLIC.match, lines) if m}


def targets(folder, root=ROOT):
    """{测试名: 它的源文件列表}。tests/名字.rs 或 tests/名字/main.rs。"""
    base = root / folder / "tests"
    found = {p.stem: [p] for p in sorted(base.glob("*.rs"))}
    found |= {p.parent.name: sorted(p.parent.rglob("*.rs")) for p in sorted(base.glob("*/main.rs"))}
    return found


def stems(files, folder):
    """改到的源文件的模块名。mod.rs 用上一级目录名；lib.rs、main.rs 说明不了什么。"""
    found = set()
    for path in files:
        if path.startswith(folder + "/src/") and path.endswith(".rs"):
            parts = Path(path).with_suffix("").parts
            name = parts[-2] if parts[-1] == "mod" else parts[-1]
            if name not in ("lib", "main", "src"):
                found.add(name)
    return found


def direct(files, folder, texts):
    """改到的测试本身，加上声明了改到的公共辅助模块的测试。"""
    found = set()
    prefix = folder + "/tests/"
    for path in files:
        if not path.startswith(prefix) or not path.endswith(".rs"):
            continue
        head = path[len(prefix):].split("/")[0].removesuffix(".rs")
        if head in texts:
            found.add(head)
        else:
            found |= {n for n, text in texts.items() if re.search(rf"\bmod {head}\b", text)}
    return found


def related(texts, modules, names):
    """按相关程度排序的测试名。同名模块最重；引用少见的改动名字次之。"""
    score = dict.fromkeys(texts, 0.0)
    for name in texts:
        score[name] += sum(10 for m in modules if re.search(rf"(^|_){re.escape(m)}(_|$)", name))
    for word in modules | names:
        if len(word) < 5:
            continue
        hits = [n for n, text in texts.items() if re.search(rf"\b{re.escape(word)}\b", text)]
        if 0 < len(hits) <= RARE:
            for name in hits:
                score[name] += 1 / len(hits)
    return sorted((n for n in texts if score[n]), key=lambda n: (-score[n], n))


def plan(files, names, known, root=ROOT, everything=False):
    """{工作区: [(包名, [测试名])]}。"""
    code = [f for f in files if f.endswith((".rs", ".wgsl", ".json", ".toml", ".txt"))]
    owners = {}
    for path in code:
        found = [(len(d), n) for n, (d, _) in known.items() if path.startswith(d + "/")]
        if found:
            owners.setdefault(max(found)[1], []).append(path)
    modules = set().union(*(stems(owners[p], known[p][0]) for p in owners)) if owners else set()
    fixed = {}
    for owner, paths, tests in ALWAYS:
        if owner in known and any(f == p or (p.endswith("/") and f.startswith(p)) for f in code for p in paths):
            fixed.setdefault(owner, set()).update(tests)
    result = {}
    hosts = set(HOSTS) & set(known) if names or modules else set()
    for package in sorted(set(owners) | hosts | set(fixed)):
        folder = known[package][0]
        found = targets(folder, root)
        if not found:
            continue
        texts = {n: "\n".join(p.read_text(encoding="utf-8") for p in ps) for n, ps in found.items()}
        mine = owners.get(package, [])
        if everything and mine:
            picked = set(texts)
        else:
            picked = direct(mine, folder, texts)
            required = fixed.get(package, set()) & texts.keys()
            picked |= required
            source = any(not f.startswith(folder + "/tests/") for f in mine)
            if source and len(texts) <= SMALL:
                picked |= set(texts)
            elif source or not mine:
                # 只有宿主需要跨包追踪同名模块，避免把其他包的 state 等误当作本包改动。
                scope = modules if package in HOSTS else stems(mine, folder)
                extra = [n for n in related(texts, scope, names) if n not in picked]
                picked.update(extra[:max(0, LIMIT - len(required))])
        if picked:
            result.setdefault(basic.workspace_of(folder), []).append((package, sorted(picked)))
    return result


def prechecks(files, known):
    """推送前要过的 [(工作区, 命令)]：改到代码的工作区查格式。"""
    todo = []
    for workspace in basic.FOLDERS:
        names = basic.affected(files, known, workspace)
        if not names:
            continue
        todo.append((workspace, ["cargo", "fmt", "--all", "--", "--check"]))
    return todo


def precheck(todo):
    """逐条跑，返回没过的命令。"""
    failed = []
    for workspace, cmd in todo:
        print(f"{workspace}：{' '.join(cmd[1:3])}", flush=True)
        if subprocess.run(cmd, cwd=ROOT / basic.FOLDERS[workspace]).returncode:
            failed.append(f"{workspace} {cmd[1]}")
    return failed


def command(package, tests):
    """一次只给 cargo 一个包，免得不同包的同名测试互相带上。不带调试信息：链接快、占盘少。"""
    select = [arg for name in tests for arg in ("--test", name)]
    return ["cargo", "test", "--locked", *basic.HOT, "--config", "profile.dev.debug=0",
            "--no-fail-fast", "-p", package, *select]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--base", default="origin/main", help="和哪里分叉（默认 origin/main）")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--list", action="store_true", help="只打印要跑的测试")
    mode.add_argument("--all", action="store_true", help="改到的包跑全部集成测试")
    args = parser.parse_args(argv)
    files, names = changes(args.base)
    known = basic.packages()
    failed = [] if args.list else precheck(prechecks(files, known))
    if failed:
        print("没过（改好再跑测试）：" + "、".join(failed))
        return 1
    todo = plan(files, names, known, everything=args.all)
    if not todo:
        print("没有要在本机跑的测试，PR 的基本检查够了")
        return 0
    for workspace, packages in todo.items():
        for package, tests in packages:
            print(f"{package}（{len(tests)} 个）：{' '.join(tests)}", flush=True)
            if not args.list:
                done = subprocess.run(command(package, tests), cwd=ROOT / basic.FOLDERS[workspace])
                if done.returncode:
                    failed.append(package)
    if failed:
        print("没过：" + " ".join(failed))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
