"""用发布构建的实际菜单、宿主和渲染库做隔离走查。在已配置的桌面编译终端运行。"""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
CLIENT = HERE.parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", CLIENT / "target")).resolve()
SOURCE = CLIENT / "desktop/src/render_host/native"


def stage(folder):
    # 沿用客户端的模块布局，替换的只有目录选择、偏好与本机授权的保存位置。
    stage = folder / "desktop/src/render_host/native"
    stage.mkdir(parents=True)
    shutil.copy2(HERE.parent / "author.md", folder / "native/author.md")
    shutil.copy2(SOURCE / "abi.rs", stage / "raw.rs")
    shutil.copytree(SOURCE / "abi", stage / "raw")
    shutil.copytree(SOURCE / "lighting", stage / "lighting")
    for file in ("menu.rs", "menu_paint.rs"):
        shutil.copy2(HERE / file, stage)
    return stage / "menu.rs"


def main():
    dist = TARGET / "mw-native/advanced/release"
    deps = TARGET / "release/deps"
    options = ["--edition", "2021", "-C", "opt-level=1", "-L", f"dependency={deps}"]
    for lib in ("mw_scene", "mw_ui", "serde_json", "png", "mw_uipaint", "egui"):
        file = max(deps.glob(f"lib{lib}-*.rlib"), key=lambda p: p.stat().st_mtime_ns)
        options.extend(["--extern", f"{lib}={file}"])
    root = Path(tempfile.mkdtemp(prefix="menu-", dir=dist.parents[1]))
    print(root, flush=True)
    (root / "walk.marker").write_text("temporary integration run", encoding="ascii")
    env = {k: v for k, v in os.environ.items() if not k.startswith("MW_NATIVE_")}
    env["CARGO_MANIFEST_DIR"] = str(CLIENT / "desktop")
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        work = Path(tmp)
        shutil.copytree(dist / "native", work / "native", ignore=shutil.ignore_patterns("live"))
        exe = work / "menu-walk.exe"
        subprocess.run(["rustc", *options, stage(work), "-o", exe], cwd=CLIENT, env=env, check=True)
        for args in ([], ["paint"]):
            subprocess.run([exe, root, *args], cwd=CLIENT, env=env, check=True)


if __name__ == "__main__":
    main()
