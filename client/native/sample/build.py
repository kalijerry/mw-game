"""显式构建独立的可信二进制 Pass 与清单，不复制外部项目的实现。"""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys


def build(renderer, work, output):
    here = Path(__file__).resolve().parent
    work.mkdir(parents=True, exist_ok=True)
    spirv = work / "palette.spv"
    subprocess.run(["slangc", here / "Palette.slang", "-entry", "tint", "-stage", "compute",
                    "-target", "spirv", "-profile", "spirv_1_5", "-fvk-use-entrypoint-name",
                    "-o", spirv], check=True)
    subprocess.run(["spirv-val", "--target-env", "vulkan1.4", spirv], check=True)
    data = ", ".join(hex(word) for word, in struct.iter_unpack("<I", spirv.read_bytes()))
    (work / "palette.hpp").write_text("constexpr uint32_t palette[] = {" + data + "};\n", encoding="ascii")
    subprocess.run(["cmake", "-S", here, "-B", work, "-G", "Ninja", "-DCMAKE_BUILD_TYPE=Release",
                    f"-DRENDERER_ROOT={renderer}", f"-DMW_OUTPUT={output}"], check=True)
    subprocess.run(["cmake", "--build", work], check=True)
    path = output / "sample/mw_sky_sample.dll"
    manifest = {
        "format": "studio-render-pass", "version": 1, "name": "palette", "abi": 1,
        "entry": "studioRenderPass", "contract": 1, "configVersion": 1,
        "platform": "windows", "architecture": "x64", "implementation": "1.0",
        "library": {"file": path.name, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()},
        "dependencies": [], "views": {"mode": "independent", "maxBatch": 1, "history": False},
        "requires": ["synchronization2"], "failure": "reject",
    }
    path.with_name("pass.json").write_text(json.dumps(manifest, indent=2), encoding="utf8")


if __name__ == "__main__":
    build(*(Path(p).resolve() for p in sys.argv[1:]))
