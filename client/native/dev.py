"""本机光影作者工具。宿主只接收反射过的计划和参数，开发机离线编译源码。"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import time
import uuid

HERE = Path(__file__).resolve().parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", HERE.parent / "target")).resolve()
DEFAULT = TARGET / "mw-native/advanced/release/native"
if not (DEFAULT / "mw_native.dll").is_file():
    DEFAULT = TARGET / "mw-native/lighting/release/native"


def control(raw):
    name, sep, value = raw.partition("=")
    if not sep or not name.isidentifier() or not name.isascii():
        raise argparse.ArgumentTypeError("需要 参数名=数值 或 参数名=default")
    if value == "default":
        return name, None
    try:
        gain = float(value)
        if 0 <= gain <= 2:
            return name, gain
    except ValueError:
        pass
    raise argparse.ArgumentTypeError("参数强度必须在 0 和 2 之间")


def signature(pack):
    return [(f, f.stat().st_mtime_ns, f.stat().st_size)
            for f in sorted(pack.rglob("*")) if f.suffix in {".ts", ".slang", ".slangh", ".json"}]


def send(folder, request, wait):
    live = folder / "live"
    live.mkdir(exist_ok=True)
    nonce = request["id"]
    tmp = live / (nonce + ".tmp")
    tmp.write_text(json.dumps(request), encoding="utf8")
    tmp.replace(live / "request.json")
    if not wait:
        print("请求已发布", nonce, flush=True)
        return None
    expires = time.monotonic() + wait
    while time.monotonic() < expires:
        receipt = live / (nonce + ".json")
        if receipt.exists():
            result = json.loads(receipt.read_text(encoding="utf8"))
            if not result["accepted"]:
                raise RuntimeError(result["reason"])
            return result
        time.sleep(.05)
    raise TimeoutError("未收到回执，检查 MW_NATIVE_DEV=1、运行目录和窗口是否在绘制")


def compile_plan(args, request):
    folder = args.native
    pack = args.pack
    key = request["variant"]
    plan = folder / "live" / request["id"] / (key + ".ir.json")
    plan.parent.mkdir(parents=True)
    if "_sr" in key or "_fg" in key:
        # 编译器反射只读静态清单。宿主仍从已验证的构建路径解析程序。
        subset = "pass" if "_sr_fg" in key else "sr" if "_sr" in key else "fg"
        manifest = Path("reconstruction", subset + ".json")
        (plan.parent / manifest).parent.mkdir()
        (plan.parent / manifest).write_bytes((folder / manifest).read_bytes())
    command = ["node", "authoring/build.mjs", "--renderer"]
    env = dict(os.environ, STUDIO_AUTHORING_OFFLINE="1")
    env.setdefault("FRAME_WORK", str(TARGET / "mw-native/work"))
    if "VULKAN_SDK" in env:
        env["PATH"] = str(Path(env["VULKAN_SDK"]) / "Bin") + os.pathsep + env["PATH"]
    for params in (["--project-root", pack, pack / (key + ".ts"), "--shaders",
                    pack / "advanced.json", "--out", plan], ["--verify", plan]):
        subprocess.run(command + params, cwd=args.renderer, env=env, check=True)
    # 编译器先在独立目录完成验证。仅按内容寻址发布新程序，不改动现有文件。
    for file in (plan.parent / ".studio/renderer").glob("*.spv"):
        if hashlib.sha256(file.read_bytes()).hexdigest() != file.stem:
            raise RuntimeError("着色器摘要错误")
        dst = folder / ".studio/renderer" / file.name
        if dst.exists():
            if hashlib.sha256(dst.read_bytes()).hexdigest() != file.stem:
                raise RuntimeError("本地着色器缓存已损坏")
            file.unlink()
        else:
            file.rename(dst)
    request["sha256"] = hashlib.sha256(plan.read_bytes()).hexdigest()


def publish(args):
    if args.inspect:
        data = send(args.native, dict(id=uuid.uuid4().hex, inspect=True), args.wait or 5)
        with args.inspect.open("x", encoding="utf8") as file:
            json.dump(data, file, ensure_ascii=False, indent=2)
        return dict(serial=data["serial"], frame=data["frame"], file=str(args.inspect))
    key = "aurora" + ("_pair" if args.stereo else "") + ("_raster" if args.raster else "")
    key += ("_sr" if args.sr else "") + ("_fg" if args.fg else "")
    if args.status or (not args.tune and (args.auto or args.watch)):
        status = send(args.native, dict(id=uuid.uuid4().hex, status=True), args.wait or 5)
        if args.status:
            return status
        key = status["variant"]
        if key not in {p.stem for p in args.pack.glob("aurora*.ts")}:
            raise RuntimeError("运行中的变体与当前工程不一致")
    request = dict(id=uuid.uuid4().hex, variant=key)
    if not args.tune:
        print("编译", key, flush=True)
        compile_plan(args, request)
    if args.look:
        request["look"] = dict(args.look)
    if args.defaults:
        request["defaults"] = True
    for name in ("debug", "quality", "exposure", "denoise", "taa", "query"):
        if (v := getattr(args, name)) is not None:
            request[name] = v
    return send(args.native, request, args.wait)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native", type=Path, default=DEFAULT)
    parser.add_argument("--pack", type=Path, default=HERE / "pack")
    parser.add_argument("--renderer", type=Path, default=HERE / "renderer")
    for flag in ("stereo", "raster", "sr", "fg"):
        parser.add_argument("--" + flag, action="store_true")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--watch", action="store_true", help="自动识别运行变体并持续编译")
    mode.add_argument("--auto", action="store_true", help="自动识别运行变体并编译一次")
    mode.add_argument("--tune", action="store_true", help="仅调整运行参数")
    mode.add_argument("--inspect", type=Path, help="保存一帧的资源、任务与同步记录")
    mode.add_argument("--status", action="store_true", help="查当前状态，不重置历史")
    parser.add_argument("--wait", type=float, default=5, help="等待回执的秒数，0 仅发布")
    parser.add_argument("--debug", type=int, choices=range(23))
    parser.add_argument("--quality", type=int, choices=range(6))
    parser.add_argument("--exposure", type=float)
    parser.add_argument("--look", type=control, action="append", help="临时覆盖，如 shafts=1.1，可重复")
    parser.add_argument("--defaults", action="store_true", help="清除所有临时美术参数")
    for option in ("taa", "denoise", "query"):
        parser.add_argument("--" + option, type=int, choices=[0, 1])
    args = parser.parse_args()
    if not math.isfinite(args.wait) or args.wait < 0:
        parser.error("等待时间需要非负有限值")
    if args.exposure is not None and not .125 <= args.exposure <= 8:
        parser.error("曝光需要在 0.125 和 8 之间")
    if (args.look or args.defaults) and not (args.tune or args.watch or args.auto):
        parser.error("临时调整请指定 --tune，随源码发布请指定 --watch 或 --auto")
    args.native = args.native.resolve()
    args.pack = args.pack.resolve()
    if not (args.native / "mw_native.dll").is_file():
        parser.error("请先构建高级包")
    previous = None
    while True:
        try:
            current = signature(args.pack)
            if current != previous:
                previous = current
                result = publish(args)
                if result is not None:
                    print(json.dumps(result, ensure_ascii=False), flush=True)
        except TimeoutError as exc:
            # 监听先于窗口启动，或窗口最小化时，下一轮重新请求运行状态。
            previous = None
            print("等待开发窗口", exc, file=sys.stderr)
            if not args.watch:
                return 1
        except (subprocess.CalledProcessError, RuntimeError, OSError) as exc:
            print("保留上一版", exc, file=sys.stderr)
            if not args.watch:
                return 1
        if not args.watch:
            return 0
        time.sleep(.35)


if __name__ == "__main__":
    sys.exit(main())
