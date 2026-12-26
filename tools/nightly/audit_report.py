"""合并同一轮独立自查的截图与失败数，保留原有附件结构。"""

from pathlib import Path
import re
import sys
import zipfile

PARTS = ("world", "blocks-a", "blocks-b")
NAME = "mw-audit-report"
HEADER = re.compile(r"# 自查报告\n\n失败 (\d+) 项。\n\n")


def combine(root: Path, sha: str) -> int:
    failures = 0
    sections = []
    images = {}
    for part in PARTS:
        folder = root / f"audit-{part}"
        text = (folder / "REPORT.md").read_text(encoding="utf-8")
        header = HEADER.match(text)
        if not header or int(header[1]) != text.count("- **FAIL**"):
            raise ValueError(f"{part} 自查报告不完整或失败数不符")
        failures += int(header[1])
        sections.append(text[header.end():].strip())
        files = {path.name: path for path in folder.glob("*.png")}
        if not files or not set(re.findall(r"截图 `([^`]+\.png)`", text)) <= files.keys():
            raise ValueError(f"{part} 缺少截图")
        duplicates = files.keys() & images.keys()
        if duplicates:
            raise ValueError(f"{part} 与其他组截图重名：{sorted(duplicates)}")
        images.update(files)
        print(f"{part}：{len(files)} 张截图，失败 {header[1]} 项")

    report = f"# 自查报告\n\n失败 {failures} 项。\n\n" + "\n\n".join(sections) + "\n"
    # PNG 已压缩，逐张写入以免合并时将整份报告读进内存。
    pending = Path(f"{NAME}.partial")
    with zipfile.ZipFile(pending, "x") as archive:
        archive.writestr(f"{NAME}/BUILD.txt", f"commit {sha}\n")
        archive.writestr(f"{NAME}/REPORT.md", report, compress_type=zipfile.ZIP_DEFLATED)
        for filename, path in sorted(images.items()):
            archive.write(path, f"{NAME}/{filename}")
    pending.rename(f"{NAME}.zip")
    return int(failures != 0)


if __name__ == "__main__":
    sys.exit(combine(Path(sys.argv[1]), sys.argv[2]))
