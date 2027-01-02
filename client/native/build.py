"""桌面本机构建。默认只生成运行目录，显式指定滚动版客户端时制作配套组件。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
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
    with file.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check_lighting(graph, entry):
    """类型相同的当前帧和历史图接反也能通过反射校验，额外核对跨阶段的数据来源。"""
    resources = graph["resources"]
    stages = {s["name"]: s["kernel"] for s in graph["steps"] if "kernel" in s}
    by_name = {r["name"]: r for r in resources}
    if by_name["frame"]["width"] != 66 * 16 or by_name["extra"]["width"] != 128:
        raise RuntimeError("高级帧参数或间接参数布局不匹配")
    words = by_name["quality"]["initial"]
    limits = [4, 192, 40, 32, 16, 3, 32, .75] * 6 + [2] * 48 + [3] * 6 + [0, 0]
    for i, (word, limit) in enumerate(zip(words, limits, strict=True)):
        value, = struct.unpack("<f", struct.pack("<I", word))
        if not 0 <= value <= limit or ((i >= 96 or (i < 48 and i % 8 != 7)) and not value.is_integer()):
            raise RuntimeError(f"质量参数 {i} 超出预算")
    eyes = 2 if "_pair" in entry else 1
    passes = [f"upscale{i}" for i in range(eyes)] if "_sr" in entry else []
    if "_fg" in entry:
        passes.append("frameGenerate")
    externals = [s for s in graph["steps"] if s["op"] == "external"]
    if [s["name"] for s in externals] != passes or ("_raster" not in entry) != ("rayQuery" in stages):
        raise RuntimeError(f"变体 {entry} 的实际步骤与选择不一致")
    for i, step in enumerate(externals):
        generate = step["name"] == "frameGenerate"
        expected = ["sceneColor", "deviceZ", "motion", "withUi"] if generate else [
            "composite", "deviceZ", "motion", "response", "upscaled"]
        binding, = step["bindings"]
        views = [p["view"] for p in binding["ports"]]
        if [resources[v["index"]]["name"] for v in views] != expected or any(
                v["first"] != (0 if generate else i) or v["count"] != 1 for v in views):
            raise RuntimeError(f"重建输入跨眼或来源错误 {step['name']}")

    def check(stage, **ports):
        connections = {p["name"]: resources[p["view"]["index"]]["name"]
                       for p in stages[stage]["args"] if "view" in p and "index" in p["view"]}
        for port, expected in ports.items():
            if connections.get(port) != expected:
                raise RuntimeError(f"光照图 {stage}.{port} 需要 {expected}，实际为 {connections.get(port)}")

    check("rayQuery" if "rayQuery" in stages else "raster", directOut="direct", diffuseOut="diffuse",
          glossyOut="glossy", guides="guide", velocity="motion", skyHistory="prev_diffuseHistory")
    if "rayQuery" in stages:
        check("rayQuery", priorMoments="prev_moments")
    check("inscatter", guide="guide", diffuse="diffuse", shadow="shadow", cloudGrid="cloudGrid")
    check("temporal", diffuse="diffuse", glossy="glossy", prevGloss="prev_glossHistory",
          prevDiffuse="prev_diffuseHistory", diffuseHistory="diffuseHistory", glossHistory="glossHistory")
    check("spatial", diffuse="diffuseHistory", glossy="glossHistory", illumOpen="diffuse",
          rawGloss="glossy", composite="composite", volume="volume")
    if "prepareSR" in stages:
        check("prepareSR", current="composite", response="response")
        if "antialias" in stages or any(r["name"] == "prev_stable" for r in resources):
            raise RuntimeError("超分变体包含多余的抗锯齿或颜色历史")
    else:
        check("antialias", current="composite", prevStable="prev_stable", resolved="stable")


def ensure_controls(pack):
    import re
    shader = (pack / "advanced/look.ts").read_text(encoding="utf8")
    host = (HERE / "src/reload.cpp").read_text(encoding="utf8")
    names = re.findall(r"look\.(\w+)", shader)
    table = host.split("controls[]={", 1)[1].split("};", 1)[0]
    if len(set(names)) != 48 or names != re.findall(r'"(\w+)"', table):
        raise RuntimeError("光影参数的名称或顺序与宿主不匹配")


def compile_pack(source, out, sample, advanced=False, sdk=None):
    pack = HERE / "pack"
    entries = ["default", "stereo", "single", "inspect"]
    if sample:
        entries += ["sample_" + entry for entry in entries]
    if advanced:
        ensure_controls(pack)
        entries += ['aurora', 'aurora_pair', 'aurora_raster', 'aurora_pair_raster']
    if sdk:
        entries += [e + suffix for e in entries if e.startswith("aurora")
                    for suffix in ("_sr", "_fg", "_sr_fg") if "_pair" not in e or suffix == "_sr"]
    command = ["node", "authoring/build.mjs", "--renderer"]
    modules = set()
    for entry in entries:
        plan = out / (entry + ".ir.json")
        run(*command, "--project-root", pack, pack / (entry + ".ts"), "--shaders",
            pack / ("advanced.json" if entry.startswith("aurora") else "shaders.json"), "--out", plan, cwd=source)
        run(*command, "--verify", plan, cwd=source)

        def collect(node):
            if "module" in node and isinstance(node["module"], str):
                modules.add(node["module"])
            return node

        graph = json.loads(plan.read_text(encoding="utf8"), object_hook=collect)
        if entry.startswith("aurora"):
            check_lighting(graph, entry)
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
    if args.nightly_out:
        import nightly
        nightly.verify_inputs(src)
    if args.sample:
        run(sys.executable, "-B", HERE / "sample/build.py", src, work / "sample", out)
    assets = []
    if args.sdk:
        from reconstruction.build import build
        assets = build(src, args.sdk, work / "extension", out / "reconstruction")
    assets += compile_pack(src, out, args.sample, args.advanced, args.sdk)
    if args.sample:
        assets.extend([out / "sample/pass.json", out / "sample/mw_sky_sample.dll"])
    runtime = ["-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded"] if args.nightly_out else []
    run("cmake", "-S", src, *runtime, "-B", work, "-G", "Ninja", "-DCMAKE_BUILD_TYPE=Release",
        "-DSTUDIO_RENDERER_ONLY=ON", "-DSTUDIO_RENDERER_CONTROL=ON",
        "-DSTUDIO_WORK=" + os.environ["FRAME_WORK"], "-DSTUDIO_RENDERER_PROJECT=" + str(HERE),
        "-DMW_SDK=" + (str(args.sdk) if args.sdk else ""),
        "-DMW_ADVANCED=" + ("ON" if args.advanced else "OFF"), "-DMW_OUTPUT=" + str(out), "-DMW_SAMPLE=" + ("ON" if args.sample else "OFF"))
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
    baseline = dict(os.environ, MW_NATIVE_PACK="base")
    for name in ["verify", "masks", "surface", "sample"]:
        opts = ["--without-sample"] if name == "sample" and not args.sample else []
        run(sys.executable, "-B", HERE / f"tests/{name}.py", dll, *opts, env=baseline)
    if args.advanced:
        run(sys.executable, "-B", HERE / "tests/advanced.py", dll, *(["--sr"] if args.sdk else []))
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
            env = dict(baseline, RUST_MIN_STACK="33554432", MW_SAVE_DIR=temp, MW_PACK_SIZE="16",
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
    # 滚动版单独编组件，客户端摘要由打包时补记。
    client = {} if args.nightly_out else {"mw-game.exe": digest(folder / "mw-game.exe")}
    status = ["git", "status", "--porcelain"]
    if args.nightly_out:
        status.append("--untracked-files=no")  # 发布任务会另存 bin 目录。
    record = {
        "host_abi": 1, "plan": 2, "sample": args.sample, "profile": args.profile,
        "renderer": output("git", "rev-parse", "HEAD", cwd=args.source),
        "renderer_revisions": args.revisions,
        "game": output("git", "rev-parse", "HEAD"), "dirty": bool(output(*status)),
        "dependencies": digest(args.source / "dependencies.json"),
        "authoring": digest(args.source / "authoring/package-lock.json"),
        "cargo": hashlib.sha256((GAME / "Cargo.lock").read_bytes().replace(b"\r\n", b"\n")).hexdigest()
        if args.nightly_out else digest(GAME / "Cargo.lock"),
        "msvc": os.environ["VCToolsVersion"],
        "rustc": output("rustc", "-V"), "node": output("node", "-v"), "python": sys.version.split()[0],
        "cmake": output("cmake", "--version").splitlines()[0], "ninja": output("ninja", "--version"),
        "slang": output("slangc", "-version").splitlines()[0],
        "vulkan_sdk": Path(os.environ["VULKAN_SDK"]).name,
        "sha256": {**client,
                   **{f.relative_to(folder).as_posix(): digest(f) for f in assets}},
    }
    if args.advanced:
        record["advanced"] = True
        if args.sdk:
            from reconstruction.build import PIN
            record["reconstruction"] = PIN
    return record


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("--nightly-out", type=Path)
    parser.add_argument("--profile", choices=["release", "debug"], default="release")
    parser.add_argument("--jobs", type=int, default=6)
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--advanced", action="store_true")
    parser.add_argument("--sample", action="store_true")
    parser.add_argument("--skip-deps", action="store_true")
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    if args.sdk:
        args.sdk = args.sdk.resolve()
        args.advanced = True
    args.source = args.source.resolve()
    args.revisions = renderer_source.check(args.source, offline=args.skip_deps)
    if args.skip_deps:
        os.environ["STUDIO_AUTHORING_OFFLINE"] = "1"
        os.environ["CARGO_NET_OFFLINE"] = "true"
    if args.nightly_out:
        if args.advanced or args.sample or args.verify or args.profile != "release" or os.environ.get("MW_WIN_CROSS") == "1":
            parser.error("滚动版要求原生 Release 基础包")
        import nightly
        return nightly.produce(args, compile_host, receipt)
    if args.advanced and args.sample:
        parser.error("高级包与调色样例使用独立目录")
    kind = "advanced" if args.sdk else "lighting" if args.advanced else "sample" if args.sample else "base"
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
    record = receipt(args, folder, assets)
    (folder / "build.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf8")
    print("本机客户端", folder / "mw-game.exe")


if __name__ == "__main__":
    main()
