#!/usr/bin/env python3
"""把目录打成 zip，保留执行位，中文文件名按 UTF-8 记录。macOS 包用，在哪个系统上打都一样。

用法：python3 -B tools/release/zip_dir.py 目录 输出.zip
"""

import sys
import zipfile
from pathlib import Path


def pack(folder, output):
    folder = Path(folder)
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in [folder, *sorted(folder.rglob("*"))]:
            archive.write(path, path.relative_to(folder.parent).as_posix())


if __name__ == "__main__":
    pack(*sys.argv[1:])
