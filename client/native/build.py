"""桌面本机构建。只生成本地运行目录，不把外部库写入版本库或发行包。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import renderer_source

HERE = Path(__file__).resolve().parent
GAME = HERE.parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", GAME / "target")).resolve()


def run(*command, cwd=GAME, **kw):
    return subprocess.run(command, cwd=cwd, check=True, **kw)


def output(*command, cwd=GAME):
    return run(*command, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
               encoding="utf8", errors="replace").stdout.strip()


def digest(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def compile_pack(source, out, sample):
    pack = HERE / "pack"
    entries = ["default", "stereo", "single", "inspect"]
    if sample:
        entries += ["sample_" + entry for entry in entries]
    command = ["node", "authoring/build.mjs", "--renderer"]
    modules = set()
    for entry in entries:
        plan = out / (entry + ".ir.json")
        run(*command, "--project-root", pack, pack / (entry + ".ts"), "--shaders",
            pack / "shaders.json", "--out", plan, cwd=source)
        run(*command, "--verify", plan, cwd=source)

        def collect(node):
            if "module" in node and isinstance(node["module"], str):
                modules.add(node["module"])
            return node

        json.loads(plan.read_text(encoding="utf8"), object_hook=collect)
    if not modules:
        raise RuntimeError("未找到离线着色器")
    for key in modules:
        if len(key) != 64 or not all(c in "0123456789abcdef" for c in key):
            raise RuntimeError("着色器摘要格式错误")
        if digest(out / ".studio/renderer" / (key + ".spv")) != key:
            raise RuntimeError("着色器内容不匹配")
    return [out / (e + ".ir.json") for e in entries] + [
        out / ".studio/renderer" / (key + ".spv") for key in sorted(modules)]


def compile_host(args, work, out):
    src = args.source
    if not args.skip_deps:
        run(sys.executable, "-B", "tools/fetch.py", "--renderer-control", cwd=src)
    if args.sample:
        run(sys.executable, "-B", HERE / "sample/build.py", src, work / "sample", out)
    assets = compile_pack(src, out, args.sample)
    if args.sample:
        assets.extend([out / "sample/pass.json", out / "sample/mw_sky_sample.dll"])
    run("cmake", "-S", src, "-B", work, "-G", "Ninja", "-DCMAKE_BUILD_TYPE=Release",
        "-DSTUDIO_RENDERER_ONLY=ON", "-DSTUDIO_RENDERER_CONTROL=ON",
        "-DSTUDIO_WORK=" + os.environ["FRAME_WORK"], "-DSTUDIO_RENDERER_PROJECT=" + str(HERE),
        "-DMW_OUTPUT=" + str(out), "-DMW_SAMPLE=" + ("ON" if args.sample else "OFF"))
    run("cmake", "--build", work, "--target", "mw_native", "--parallel", str(args.jobs))
    return [out / "mw_native.dll", *assets]


def build_client(args, folder):
    # 调试构建保留较多栈上临时变量。
    common = ["--locked", "-p", "mw-desktop", "--bin", "mw-game", "-j", str(args.jobs)]
    if args.profile == "debug":
        run("cargo", "rustc", *common, "--", "-C", "link-arg=/STACK:16777216")
    else:
        run("cargo", "build", "--release", *common)
    shutil.copy2(TARGET / args.profile / "mw-game.exe", folder)


def verify(args, folder):
    dll = folder / "native/mw_native.dll"
    for name in ["verify", "masks", "surface", "sample"]:
        opts = ["--without-sample"] if name == "sample" and not args.sample else []
        run(sys.executable, "-B", HERE / f"tests/{name}.py", dll, *opts)
    result = run("cargo", "test", "--locked", "-p", "mw-desktop", "--lib", "--no-run",
                 "--message-format=json-render-diagnostics", "-j", str(args.jobs), stdout=subprocess.PIPE)
    tests = [a["executable"] for a in map(json.loads, result.stdout.splitlines())
             if a.get("executable") and a["target"]["name"] == "mw_desktop" and a["profile"]["test"]]
    if len(tests) != 1:
        raise RuntimeError("找不到唯一的桌面端测试程序")
    exe = folder / "walk.exe"
    shutil.copy2(tests[0], exe)
    try:
        with tempfile.TemporaryDirectory() as temp:
            env = dict(os.environ, RUST_MIN_STACK="33554432", MW_SAVE_DIR=temp, MW_PACK_SIZE="16",
                       MW_NATIVE_VALIDATE="1", MW_NATIVE_COUNTERS="1", MW_NATIVE_SAMPLE="0")
            for key in ["MW_NATIVE_PIPE", "MW_NATIVE_METRICS", "MW_SCENE_CAPTURE"]:
                env.pop(key, None)
            run(exe, "render_host::native", env=env)
            for eyes in ["0", "1"]:
                env.update(MW_NATIVE_STEREO=eyes, MW_NATIVE_MASK="lens" if eyes == "1" else "")
                run(exe, "--ignored", "--nocapture", "render_host::native::walk", env=env)
    finally:
        exe.unlink(missing_ok=True)


def receipt(args, folder, assets):
    # 增量构建可能留下旧版本的着色器。只记录本次图实际引用的模块。
    files = [folder / "mw-game.exe", *assets]
    record = {
        "host_abi": 1, "plan": 2, "sample": args.sample, "profile": args.profile,
        "renderer": output("git", "rev-parse", "HEAD", cwd=args.source),
        "renderer_revisions": args.revisions,
        "game": output("git", "rev-parse", "HEAD"), "dirty": bool(output("git", "status", "--porcelain")),
        "dependencies": digest(args.source / "dependencies.json"),
        "authoring": digest(args.source / "authoring/package-lock.json"),
        "cargo": digest(GAME / "Cargo.lock"), "msvc": os.environ["VCToolsVersion"],
        "rustc": output("rustc", "-V"), "node": output("node", "-v"), "python": sys.version.split()[0],
        "cmake": output("cmake", "--version").splitlines()[0], "ninja": output("ninja", "--version"),
        "slang": output("slangc", "-version").splitlines()[0],
        "vulkan_sdk": Path(os.environ["VULKAN_SDK"]).name,
        "sha256": {f.relative_to(folder).as_posix(): digest(f) for f in files},
    }
    (folder / "build.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf8")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("--profile", choices=["release", "debug"], default="release")
    parser.add_argument("--jobs", type=int, default=6)
    parser.add_argument("--sample", action="store_true")
    parser.add_argument("--skip-deps", action="store_true")
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    args.source = args.source.resolve()
    args.revisions = renderer_source.check(args.source, offline=args.skip_deps)
    if args.skip_deps:
        os.environ["STUDIO_AUTHORING_OFFLINE"] = "1"
        os.environ["CARGO_NET_OFFLINE"] = "true"
    kind = "sample" if args.sample else "base"
    folder = TARGET / "mw-native" / kind / args.profile
    # CMake 缓存记录了绝对源码路径。子模块和独立源码之间切换时不要共用。
    source_id = hashlib.sha256(os.fsencode(os.path.normcase(args.source))).hexdigest()[:12]
    work = folder.parent / f"{args.profile}-build-{source_id}"
    out = folder / "native"
    out.mkdir(parents=True, exist_ok=True)
    assets = compile_host(args, work, out)
    build_client(args, folder)
    if args.verify:
        verify(args, folder)
    receipt(args, folder, assets)
    print("本机客户端", folder / "mw-game.exe")


if __name__ == "__main__":
    main()
