"""固定子模块和独立源码的对应修订。在执行任何渲染库脚本之前检查。"""
import argparse
import json
from pathlib import Path
import subprocess


HERE = Path(__file__).resolve().parent


def git(path, *args):
    return subprocess.run(["git", "-C", path, *args], check=True, stdout=subprocess.PIPE,
                          encoding="utf-8", errors="replace").stdout.strip()


def check(source, *, offline, here=HERE):
    pins = json.loads((here / "renderer.lock").read_text(encoding="utf-8"))
    source = source.resolve()
    module = here / "renderer"
    if source == module.resolve():
        expected = f"160000 {pins['sha256']} 0\trenderer"
        if git(here, "ls-files", "--stage", "--", "renderer") != expected:
            raise SystemExit("子模块指针与 renderer.lock 不一致，请核对游戏源码及索引")
        if not (module / ".git").exists():
            if offline:
                raise SystemExit("请先在游戏根目录运行 git submodule update --init -- client/native/renderer")
            # 只补缺失的工作树。已经检出的版本和本地编辑交给开发者处理。
            git(here, "submodule", "update", "--init", "--checkout", "--", "renderer")
    if not (source / ".git").exists():
        raise SystemExit(f"需要渲染库的独立 Git 工作树，未找到 {source}")
    algorithm = git(source, "rev-parse", "--show-object-format")
    head = git(source, "rev-parse", "HEAD")
    if head != pins.get(algorithm) or git(source, "status", "--porcelain", "--untracked-files=normal"):
        raise SystemExit(f"需要干净的渲染库工作树，期望 {pins.get(algorithm)}，当前 {head}。"
                         "请先保存修改，再更新子模块或通过 -RendererRoot 选择独立源码")
    return pins


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    check(args.source, offline=args.offline)
