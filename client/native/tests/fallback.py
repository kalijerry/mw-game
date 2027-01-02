"""在临时副本中逐个省略运行依赖。需要支持两个外部步骤的单目桌面。"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
CASES = (
    ("both", (), None),
    ("sr", ("--without-fg",), None),
    ("fg", ("--without-sr",), None),
    ("none", ("--without-fg", "--without-sr"), None),
    ("fg", (), "libxess.dll"),
    ("sr", (), "libxess_fg.dll"),
    ("sr", (), "libxell.dll"),
    ("none", (), "mw_reconstruct.dll"),
)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("dll", type=Path)
    ap.add_argument("--frames", type=int, default=32)
    ap.add_argument("--validate", action="store_true")
    args = ap.parse_args()
    src = args.dll.resolve().parent
    if not (src / "reconstruction/pass.json").is_file() or args.frames < 16:
        ap.error("需要带重建模块的构建，至少提交 16 帧")
    env = dict(os.environ, MW_NATIVE_DEV="0", MW_NATIVE_HDR="0")
    with TemporaryDirectory(prefix="mw-reconstruct-") as tmp:
        folder = Path(tmp)
        dll = folder / "mw_native.dll"
        shutil.copyfile(src / dll.name, dll)
        shutil.copytree(src / ".studio/renderer", folder / ".studio/renderer")
        for name in src.glob("aurora*.ir.json"):
            shutil.copyfile(name, folder / name.name)
        deps = folder / "reconstruction"
        shutil.copytree(src / deps.name, deps)
        for i, (expect, opts, skip) in enumerate(CASES):
            print("走查", expect, skip or opts, flush=True)
            if skip:
                (deps / skip).rename(folder / "omitted")
            try:
                cmd = [sys.executable, "-B", HERE / "presentation.py", dll, folder / f"{i}.jsonl",
                       "--frames", str(args.frames), "--expect", expect, *opts]
                if args.validate:
                    cmd.append("--validate")
                subprocess.run(cmd, env=env, cwd=folder, check=True, timeout=150)
            finally:
                if skip:
                    (folder / "omitted").rename(deps / skip)


if __name__ == "__main__":
    main()
