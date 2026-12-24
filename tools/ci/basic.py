#!/usr/bin/env python3
"""PR 的基本检查：只对改到的包和直接依赖它们的包做格式检查、clippy 和单元测试。

用法：python3 -B tools/ci/basic.py 工作区 lint|test|test-ui [--base 提交] [--list | --all]
工作区是 root、client 或 network。--list 只打印要查的包；--all 编译整个工作区（给主干写缓存用）。
集成测试、玩法、回放和联机整链不在这里，只在版本标签上跑。
"""

import argparse
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FOLDERS = {"root": ".", "client": "client", "network": "network"}
TABLES = ("dependencies", "dev-dependencies", "build-dependencies")
# 把整个世界或厂区搭起来再跑的单元测试，PR 上不跑，由主干每天的完整测试和版本标签覆盖。
SLOW = ["players::deck_live::", "campus::tests::every_campus_builds_and_reopens",
        "nuclear::verify::nuclear_zone_generates_power_and_keeps_running_after_reopen",
        "running_hall::tests::every_sample_runs",
        "vista::tests::every_vista_builds_and_reopens"]
# 内容和装配经由中间包传到服务端，“改到的包和直接依赖者”盖不住它：改到这些包时，让服务端真的装配几次
# 工厂线（#3040 曾因一张配方缺物品让联机服务端装不起整条线，PR 检查全绿）。
SERVER_FACTORY = ("mw-content", "mw-factory-host", "mw-mod-machine", "mw-packs")
SERVER_SMOKE = ["cargo", "test", "--locked", "-p", "mw-network", "--lib", "--", "authority::factory::clock_tests"]

# 配方改动会让别处的料断了来源，只有客户端的两个集成测试看得出来（#3057 曾让魔法可达性在主干变红）。
# 两个都是秒级的，改到配方时在 PR 上跑。
RECIPE_PATHS = ("crates/mw-content/", "crates/mw-packs/data/")
RECIPE_SMOKE = ["cargo", "test", "--locked", "-p", "mw-play",
                "--test", "ingredient_sources", "--test", "magic_recipes"]

# 桌面包的进游戏和叠加层测试约占一半时间，单独放一台机器（test-ui），test 那台跑其余的。
UI = ("voxel_app::", "overlay::")

# 单元测试的时间主要花在生成地形上。只给这两个包开优化：全部开优化时 CI 编译慢好几分钟，得不偿失。
HOT = [arg for name in ("mw-world", "mw-worldgen")
       for arg in ("--config", f"profile.dev.package.{name}.opt-level=2")]
# 桌面测试反复生成全部方块贴图，图形包不优化时单个测试要一分半以上；只在跑桌面测试时多开它。
DESKTOP_HOT = ["--config", "profile.dev.package.mw-graphics.opt-level=2"]


def workspace_of(folder):
    head = folder.split("/", 1)[0]
    return head if head in ("client", "network") else "root"


def manifest_deps(data):
    tables = [data.get(t, {}) for t in TABLES]
    tables += [target.get(t, {}) for target in data.get("target", {}).values() for t in TABLES]
    return {spec.get("package", name) if isinstance(spec, dict) else name
            for table in tables for name, spec in table.items()}


def packages(root=ROOT):
    """{包名: (目录, 依赖的包名)}，只看版本库里跟踪的清单。"""
    listed = subprocess.run(["git", "ls-files", "*Cargo.toml"], cwd=root, capture_output=True, text=True, check=True)
    found = {}
    for path in listed.stdout.split():
        data = tomllib.loads((root / path).read_text(encoding="utf-8"))
        if "package" in data:
            folder = Path(path).parent.as_posix()
            found[data["package"]["name"]] = (folder, manifest_deps(data))
    return found


def toolchain_covers(path, workspace):
    """哪个工作区受这个工具链文件影响：网络工作区没有独立配置，沿用根目录。"""
    if not path.rsplit("/", 1)[-1].startswith("rust-toolchain"):
        return False
    owner = workspace_of(path)
    return owner == workspace or (owner == "root" and workspace == "network")


def affected(changed, known, workspace):
    """这个工作区里要查的包：改到的，加上直接依赖它们的。"""
    code = [f for f in changed if f.endswith((".rs", ".wgsl")) or f.rsplit("/", 1)[-1] == "Cargo.toml"]
    if any(toolchain_covers(f, workspace) for f in changed):
        return sorted(n for n, (d, _) in known.items() if workspace_of(d) == workspace)
    touched = set()
    for path in code:
        owners = [(len(d), n) for n, (d, _) in known.items() if path.startswith(d + "/")]
        if owners:
            touched.add(max(owners)[1])
    wanted = touched | {n for n, (_, deps) in known.items() if deps & touched}
    return sorted(n for n in wanted if workspace_of(known[n][0]) == workspace)


def closure(name, known):
    """name 直接和间接依赖的所有包。"""
    seen, todo = set(), [name]
    while todo:
        for dep in known[todo.pop()][1]:
            if dep in known and dep not in seen:
                seen.add(dep)
                todo.append(dep)
    return seen


def server_smoke(changed, known, names):
    """要不要另跑服务端装配工厂线：改到了工厂内容或装配，而 mw-network 本来不在要查的包里。"""
    touched = any(path.startswith(known[n][0] + "/") for path in changed for n in SERVER_FACTORY if n in known)
    return touched and "mw-network" not in names


def extra_checks(changed, known, names, workspace, step):
    """改到的包之外还要跑的测试。返回 [(包名, 命令)]；只改数据文件时“要查的包”是空的，靠它让 CI 仍然装工具链。"""
    if step != "test":
        return []
    if workspace == "network" and server_smoke(changed, known, names):
        return [("mw-network", [*SERVER_SMOKE[:3], *HOT, *SERVER_SMOKE[3:]])]
    if workspace == "client" and any(f.startswith(RECIPE_PATHS) for f in changed):
        return [("mw-play", [*RECIPE_SMOKE[:3], *HOT, *RECIPE_SMOKE[3:]])]
    return []


def commands(step, names, known, root=ROOT):
    """一步要执行的命令。没有对应目标时不能传 --lib 或 --bins。"""
    if step == "test-ui":
        skips = [arg for name in SLOW for arg in ("--skip", name)]
        return [["cargo", "test", "--locked", *HOT, *DESKTOP_HOT, "-p", "mw-desktop", "--lib", "--", *UI, *skips]]
    select = [arg for name in names for arg in ("-p", name)]
    if step == "lint":
        return [["cargo", "fmt", "--all", "--", "--check"],
                ["cargo", "clippy", "--locked", *select, "--all-targets", "--", "-D", "warnings"]]
    sources = [root / known[name][0] / "src" for name in names]
    kinds = []
    if any((s / "lib.rs").exists() for s in sources):
        kinds.append("--lib")
    if any((s / "main.rs").exists() or (s / "bin").is_dir() for s in sources):
        kinds.append("--bins")
    if not kinds:
        return []
    elsewhere = UI if "mw-desktop" in names else ()
    skips = [arg for name in (*SLOW, *elsewhere) for arg in ("--skip", name)]
    hot = HOT + DESKTOP_HOT if "mw-desktop" in names else HOT
    return [["cargo", "test", "--locked", *hot, *select, *kinds, "--", *skips]]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("workspace", choices=FOLDERS)
    parser.add_argument("step", choices=("lint", "test", "test-ui"), help="格式与 clippy、单元测试，或桌面界面测试")
    parser.add_argument("--base", default="HEAD^1", help="和哪个提交比（PR 的合并提交里第一个父提交是主干）")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--list", action="store_true")
    mode.add_argument("--all", action="store_true")
    args = parser.parse_args(argv)
    folder = ROOT / FOLDERS[args.workspace]
    if args.all and args.step != "test-ui":
        todo = [["cargo", "clippy", "--locked", "--workspace", "--all-targets"] if args.step == "lint"
                else ["cargo", "test", "--locked", *HOT, "--workspace", "--lib", "--bins", "--no-run"]]
    else:
        diff = subprocess.run(["git", "diff", "--name-only", args.base, "HEAD"], cwd=ROOT,
                              capture_output=True, text=True, check=True).stdout.split()
        known = packages()
        names = affected(diff, known, args.workspace)
        if args.step == "test-ui":
            names = [name for name in names if name == "mw-desktop"]
        extra = extra_checks(diff, known, names, args.workspace, args.step)
        if args.list:
            print(" ".join(names or [name for name, _ in extra]))
            return 0
        if not names and not extra:
            print("没有要查的包")
            return 0
        print("要查的包：" + " ".join(names), flush=True)
        todo = commands(args.step, names, known) if names else []
        todo += [command for _, command in extra]
        if args.step == "test" and args.workspace == "client" and any(f.endswith(".wgsl") for f in diff):
            todo.append(["cargo", "test", "--locked", "-p", "mw-graphics", "--test", "builtin_shaders"])
    for command in todo:
        print("+ " + " ".join(command), flush=True)
        done = subprocess.run(command, cwd=folder)
        if done.returncode:
            return done.returncode
    return 0


if __name__ == "__main__":
    sys.exit(main())
