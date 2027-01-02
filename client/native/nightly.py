"""滚动版 Windows x64 渲染组件。开发机制作，打包机不需要渲染器源码或图形工具。"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

import nightly_payload as data
from nightly_payload import require
from renderer_source import git

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ARCHIVE = "mw-native.zip"
DESTINATIONS = ("native", "licenses/renderer")


def index():
    return (ROOT / "THIRD_PARTY_LICENSES.txt").read_text(encoding="utf8")


def notices():
    # 重用已纳入游戏开源清单的许可原文，只在实际装入渲染库的包内另附一份。
    parts = index().split("\n" + "=" * 72 + "\n")
    title = "Windows x64 滚动版可选渲染组件"
    require(parts.count(title) == 1, "缺少渲染组件许可附录")
    section = parts[parts.index(title) + 1].strip()
    apache = next((s.strip() for s in parts if s.strip().startswith("Apache License")
                   and "Version 2.0, January 2004" in s and "END OF TERMS AND CONDITIONS" in s), None)
    require(apache and "Permission is hereby granted" in section, "第三方许可不完整")
    grant = (HERE / "renderer-license.md").read_text(encoding="utf8")
    letter = grant.split("## 书面授权\n", 1)[1].split("\n## ", 1)[0].strip()
    require("8293838430" in grant and letter in section, "缺少项目书面授权")
    third_party = section.split("\n\n第三方署名与许可\n\n", 1)[1]
    return {data.GRANT: grant.encode(), data.NOTICES: (apache + "\n\n" + third_party + "\n").encode()}


def identity():
    commit = git(ROOT, "rev-parse", "HEAD")
    stamp = os.environ.get("MW_BUILD", "")
    require(re.fullmatch(r"[0-9]{8}-" + commit[:8], stamp), "请使用本次滚动版的 MW_BUILD")
    run = os.environ.get("MW_RUN_ID", "")
    require(re.fullmatch(r"[0-9]{1,32}", run), "请传入同次滚动任务的 MW_RUN_ID")
    pins = data.read_json((HERE / "renderer.lock").read_bytes())
    require(git(HERE, "ls-files", "--stage", "--", "renderer") == f"160000 {pins['sha256']} 0\trenderer",
            "渲染库版本锁与子模块不一致")
    require(not git(ROOT, "status", "--porcelain", "--untracked-files=no"), "存在未提交的源码修改")
    return {
        "host_abi": 1, "plan": 2, "profile": "release", "sample": False, "dirty": False,
        "game": commit, "stamp": stamp, "run": run,
        "platform": "windows-x64", "renderer": pins["sha256"], "renderer_revisions": pins,
        "cargo": data.digest((HERE.parent / "Cargo.lock").read_bytes().replace(b"\r\n", b"\n")),
    }


def verify_inputs(source):
    pins = data.read_json((source / "dependencies.json").read_bytes())
    notice = " ".join(notices()[data.NOTICES].decode().split())
    for key, filename in (("json", "LICENSE.MIT"), ("spsc", "LICENSE")):
        path = Path(os.environ["FRAME_WORK"]) / "deps" / key
        revision = pins[key][1]
        require(git(path, "rev-parse", "HEAD") == revision and not git(path, "status", "--porcelain"),
                f"渲染依赖缺失、版本不符或被修改 {key}")
        text = (path / filename).read_text(encoding="utf8")
        _, author, terms = text.strip().split("\n\n", 2)
        require(revision in notice and author in notice and " ".join(terms.split()) in notice,
                f"请更新依赖署名及许可 {key}")
    sdk = Path(os.environ["VULKAN_SDK"]).name
    require(f"Vulkan SDK {sdk}）" in notice, "请核对该 SDK 版本的第三方声明")


def inspect_host(dll):
    result = subprocess.check_output(["dumpbin", "/exports", "/dependents", dll],
                                     text=True, errors="replace")
    require("mw_render_v1" in result, "缺少渲染宿主接口")
    require(not re.search(r"(?im)^\s*(msvcp|vcruntime|concrt)\w*\.dll\s*$", result),
            "滚动版渲染库仍依赖外置编译器运行库")


def produce(args, target, compile_host, receipt):
    """直接配对本次带录制功能和符号的客户端，不再次调用 Cargo 重编。"""
    expected = identity()
    exe = args.nightly_client.resolve(strict=True)
    require(exe.name == data.EXE and args.source == (HERE / "renderer").resolve(), "需要本次客户端及固定子模块")
    archive = exe.with_name(ARCHIVE)
    require(not archive.exists(), "请使用空的中间产物目录")
    client = exe.read_bytes()
    data.pe64(client, dll=False)
    require(expected["stamp"].encode("ascii") in client, "客户端未嵌入本次构建标记")
    require(data.digest(client) == data.digest((target / "release" / data.EXE).read_bytes()),
            "传入的客户端与本次编译产物不一致")
    with tempfile.TemporaryDirectory(prefix="mw-native-") as t:
        folder = Path(t) / "dist"
        out = folder / "native"
        out.mkdir(parents=True)
        files = compile_host(args, Path(t) / "work", out)
        inspect_host(out / "mw_native.dll")
        verify_inputs(args.source)
        manifest = receipt(args, folder, files)
        manifest.update({k: expected[k] for k in ("platform", "stamp", "run")})
        legal = notices()
        payload = {f.relative_to(folder).as_posix(): f.read_bytes() for f in files}
        payload.update(legal)
        manifest["sha256"].update({k: data.digest(v) for k, v in legal.items()})
        payload[data.BUILD] = (json.dumps(manifest, indent=2) + "\n").encode()
        require(expected == identity(), "编译期间检出发生变化")
        data.validate(payload, client, expected, legal)
        with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED) as z:
            for name, raw in sorted(payload.items()):
                z.writestr(name, raw)
    data.validate(data.read_archive(archive), exe.read_bytes(), expected, legal)
    print("滚动版组件", archive, data.digest(archive.read_bytes()))


def check_installed(client, license_file, build, payload):
    config = identity()
    require(license_file.decode("utf8").replace("\r\n", "\n").startswith(index()),
            "客户端许可清单不完整")
    # Windows 超分组件在首行之后追加自己的版本与摘要。
    lines = build.decode("utf8").splitlines()
    require(lines and lines[0] == f"build {config['stamp']} commit {config['game']}" and
            not any(line.startswith("build ") for line in lines[1:]), "成品构建标记与任务不符")
    data.validate(payload, client, config, notices())


def install(bundle, folder):
    for name in DESTINATIONS:
        require(not os.path.lexists(folder / name), f"成品内已存在 {name}")
    require(not (folder / "licenses").is_symlink(), "许可目录不能是链接")
    payload = data.read_archive(bundle)
    check_installed((folder / data.EXE).read_bytes(), (folder / data.INDEX).read_bytes(),
                    (folder / "BUILD.txt").read_bytes(), payload)
    for name, raw in payload.items():
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as out:
            out.write(raw)
    print("已装入", len(payload), "份渲染文件")


def check_archive(path):
    payload = data.read_archive(path, final=True)
    require({data.EXE, data.INDEX, "BUILD.txt"} <= payload.keys(), "成品缺客户端、许可清单或构建号")
    check_installed(payload.pop(data.EXE), payload.pop(data.INDEX), payload.pop("BUILD.txt"), payload)
    print("成品归档复核通过", path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(required=True, dest="action")
    stage = commands.add_parser("install")
    stage.add_argument("bundle", type=Path)
    stage.add_argument("folder", type=Path)
    commands.add_parser("verify").add_argument("zip", type=Path)
    options = parser.parse_args()
    if options.action == "install":
        install(options.bundle, options.folder)
    else:
        check_archive(options.zip)
