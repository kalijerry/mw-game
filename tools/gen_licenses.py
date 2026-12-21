"""按依赖清单收集随发布包分发的开源库许可证全文，写成一个文本文件。

用法：python3 -B tools/gen_licenses.py <输出文件>
范围是客户端、服务端和 MCP 服务三个工作区锁定的全部外部包（宁多勿漏）。
包里自带许可证文件的原样收录；没带的按其声明的许可证指向同一份标准文本：Apache-2.0 和
CC0-1.0 取自其他依赖包内的原文，MIT 用 tools/licenses/MIT.txt。
"""

import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
MANIFESTS = ("Cargo.toml", "client/Cargo.toml", "network/Cargo.toml")
# 按优先顺序；后两项是在已收录正文里认出标准文本的开头。
STANDARD = ("Apache-2.0", "MIT", "CC0-1.0")
OPENING = {"Apache-2.0": "Apache License", "CC0-1.0": "Creative Commons Legal Code"}
NAMED = re.compile(r"(licen[sc]e|copying|unlicense|notice|copyright)", re.I)


def packages():
    found = {}
    for manifest in MANIFESTS:
        output = subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--locked",
             "--manifest-path", str(ROOT / manifest)])
        for package in json.loads(output)["packages"]:
            if package["source"]:
                found[package["name"], package["version"]] = package
    return [found[key] for key in sorted(found)]


def license_files(folder):
    """根目录和 licenses/ 里的许可证文件，以及内嵌字体旁的授权文本。"""
    files = [p for p in folder.iterdir() if p.is_file() and NAMED.match(p.name)]
    for sub in folder.iterdir():
        if sub.is_dir() and re.fullmatch(r"licen[sc]es?", sub.name, re.I):
            files += [p for p in sub.iterdir() if p.is_file()]
    files += folder.glob("fonts/*.txt")
    return sorted(files)


def standard_number(spdx, texts):
    """标准文本在附录里的编号；找不到返回空。"""
    if spdx == "MIT":
        body = (ROOT / "tools/licenses/MIT.txt").read_text(encoding="utf-8").strip()
        return texts.setdefault(body, len(texts) + 1)
    return next((number for body, number in texts.items()
                 if body.startswith(OPENING[spdx]) and spdx[-3:] in body), None)


def render(items):
    """items 是 (名称, 版本, 许可证, 地址, [(文件名, 正文)])。相同正文只收一次。"""
    texts, rows, missing = {}, [], []
    for name, version, spdx, url, files in items:
        refs = []
        for _, body in files:
            body = body.replace("\r\n", "\n").strip()
            refs.append(texts.setdefault(body, len(texts) + 1))
        rows.append((name, version, spdx, url, refs))
    index = []
    for name, version, spdx, url, refs in rows:
        if not refs:
            numbers = (standard_number(s, texts) for s in STANDARD if s in (spdx or ""))
            refs = [n for n in numbers if n][:1]
            if not refs:
                missing.append(f"{name} {version}")
        where = "".join(f"[{r}]" for r in dict.fromkeys(refs)) or "见项目地址"
        index.append(f"{name} {version}  {spdx or '见正文'}  {url or ''}  {where}")
    out = ["mw-game 发布包使用的开源库及其许可证", "",
           "字体 MW Sans SC 的许可证在 assets/fonts/OFL.txt。", "", *index]
    for body, number in texts.items():
        out += ["", "=" * 72, f"[{number}]", "=" * 72, body]
    return "\n".join(out) + "\n", missing


def main():
    # Windows 运行器的默认控制台编码写不出中文。
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    items = []
    for p in packages():
        files = [(f.name, f.read_text(encoding="utf-8", errors="replace"))
                 for f in license_files(Path(p["manifest_path"]).parent)]
        items.append((p["name"], p["version"], p["license"], p["repository"], files))
    text, missing = render(items)
    Path(sys.argv[1]).write_text(text, encoding="utf-8", newline="\n")
    for name in missing:
        # 不让打包失败，只提醒补标准文本。
        print(f"没有可附的许可证文本：{name}", file=sys.stderr)
    print(f"已收录 {len(items)} 个库的许可证")
    return 0


if __name__ == "__main__":
    sys.exit(main())
