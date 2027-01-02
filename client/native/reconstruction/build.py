"""从固定的本机开发包构建可选重建模块。所有文件均来自同一修订。"""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess
import sys

PIN = "8fe81bdbbaf00b3c1b733fd0d830c333dc84e6f0"
FILES = {
    "bin/libxess.dll": "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7",
    "bin/libxell.dll": "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7",
    "bin/libxess_fg.dll": "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27",
    "LICENSE.txt": "784be42c39a4a4d03cf85d88e15e59d75828fca773ce45b8dbfffbd7eaf208df",
    "third-party-programs.txt": "e8d8899dbfc4de0e8ca25560be9358e03c1405d7c956d20a1838c3c709b9b51c",
}


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def build(renderer, sdk, work, out):
    def git(*args):
        return subprocess.check_output(["git", "-C", sdk, *args], text=True).strip()
    if git("rev-parse", "HEAD") != PIN or git("status", "--porcelain", "--", "inc"):
        raise ValueError("请使用指定修订的干净开发包")
    out.mkdir(parents=True, exist_ok=True)
    assets = []
    dependencies = []
    for file, expected in FILES.items():
        path = sdk / file
        if digest(path) != expected:
            raise ValueError("开发包摘要不符 " + file)
        copy = out / path.name
        shutil.copy2(path, copy)
        assets.append(copy)
        if path.suffix == ".dll":
            dependencies.append(dict(file=path.name, sha256=expected))
    here = Path(__file__).parent
    work.mkdir(parents=True, exist_ok=True)
    # 着色器随开发模块离线编译，运行时不搜索编译器。
    source = ""
    for entry in ("cover", "encode"):
        file = work / (entry + ".dxil")
        subprocess.run(["slangc", here / "Hdr.slang", "-target", "dxil", "-profile", "sm_6_0",
                        "-entry", entry, "-o", file], check=True)
        data = ",".join(str(b) for b in file.read_bytes())
        source += "alignas(16) constexpr unsigned char " + entry + "[] = {" + data + "};\n"
    (work / "hdr.inc").write_text(source, encoding="ascii")
    subprocess.run(["cmake", "-S", here, "-B", work, "-G", "Ninja", "-DCMAKE_BUILD_TYPE=Release",
                    f"-DRENDERER_ROOT={renderer}", f"-DSDK={sdk}", f"-DMW_OUTPUT={out}"], check=True)
    subprocess.run(["cmake", "--build", work], check=True)
    wrapper = out / "mw_reconstruct.dll"
    common = dict(abi=1, contract=1, configVersion=1, failure="reject",
                  views=dict(mode="single", maxBatch=1, history=True))
    passes = [dict(common, name="upscale", entry="studioRenderPassByName", requires=["synchronization2"]),
              dict(common, name="frameGenerate", entry="studioSubmitPassByName",
                   requires=["D3D12_RESOURCE", "D3D12_FENCE"])]
    manifest = dict(format="studio-render-pass", version=2, implementation="1.0.0", platform="windows",
                    architecture="x64", library=dict(file=wrapper.name, sha256=digest(wrapper)),
                    dependencies=dependencies, passes=passes)
    # 每次只选一份清单。单项变体无需装载另一项的依赖，联合变体只加载一份包装库。
    for name, active, deps in (("pass", passes, dependencies), ("sr", passes[:1], dependencies[:1]),
                               ("fg", passes[1:], dependencies[1:])):
        entry = out / (name + ".json")
        entry.write_text(json.dumps(dict(manifest, passes=active, dependencies=deps), indent=2), encoding="utf8")
        assets.append(entry)
    return [*assets, wrapper]


if __name__ == "__main__":
    build(*(Path(p).resolve() for p in sys.argv[1:]))
