"""代码地图：从各包清单和入口文件顶部的 `//!` 生成 docs/code-map.md。

    python3 -B tools/code_map.py                 重新生成
    python3 -B tools/code_map.py 电网            按包名、说明或领域查
    python3 -B tools/code_map.py crates/x/a.rs   查一个文件归哪个包
"""

from collections import Counter
from pathlib import Path
import re
import subprocess
import sys
import tomllib

from code_map_rules import DOMAINS
from project_files import ROOT, entries

MAP = "docs/code-map.md"
# 提交作者名到账号名。没列出的作者照样计入总数。
AUTHORS = {"ZHANG DAWEI": "kalijerry", "kalijerry": "kalijerry", "HOTXIANG": "HOTXIANG"}
HEADER = """# 代码地图

由 `python3 -B tools/code_map.py` 生成，不要手改。说明取自各包入口文件顶部的 `//!`，改那里再重新生成。
负责人是提交历史里占三分之二以上的作者，占不到的留空。领域划分写在各包清单的 `[package.metadata.code-map]`，老包在 `tools/code_map_rules.py`。
模块之间怎么配合见[模块总览](overview/README.md)。
"""


# 各包清单里自己声明的领域，`packages` 读清单时填。
DECLARED = {}


def domain(name):
    if name in DECLARED:
        return DECLARED[name] if DECLARED[name] in DOMAINS else None
    stem = name.removeprefix("mw-").removeprefix("mod-")
    for key in (stem, stem.split("-")[0]):
        for title, words in DOMAINS.items():
            if key in words.split():
                return title
    return None


def summary(text):
    """`//!` 第一段的第一句。"""
    paragraph = []
    for line in text.splitlines():
        if line.startswith("//!"):
            part = line[3:].strip()
            if part:
                paragraph.append(part)
            elif paragraph:
                break
        elif paragraph:
            break
    joined = ""
    for part in paragraph:
        # 只有两段西文之间需要补空格。
        gap = " " if joined and joined[-1].isascii() and part[0].isascii() else ""
        joined += gap + part
    first = re.split(r"。|(?<=\w)\.(?=\s|$)", joined)[0]
    first = re.sub(r"\[([^\]]*)\](\([^)]*\)|\[[^\]]*\])?", r"\1", first)
    return first.replace("|", "\\|")


def packages(root):
    """(包名, 目录, 入口文件, 说明)，按包名排序。"""
    found = []
    for manifest in entries(root):
        if manifest.name != "Cargo.toml":
            continue
        data = tomllib.loads(manifest.read_text(encoding="utf-8"))
        if "package" not in data:
            continue
        folder = manifest.parent
        declared = data["package"].get("metadata", {}).get("code-map", {}).get("domain")
        if declared:
            DECLARED[data["package"]["name"]] = declared
        candidates = [data.get("lib", {}).get("path"), "src/lib.rs", "src/main.rs"]
        candidates += [item.get("path") for item in data.get("bin", [])]
        entry = next((folder / p for p in candidates if p and (folder / p).is_file()), None)
        found.append((
            data["package"]["name"],
            folder.relative_to(root).as_posix(),
            entry.relative_to(root).as_posix() if entry else "",
            summary(entry.read_text(encoding="utf-8")) if entry else "",
        ))
    return sorted(found)


def rows(text):
    """总表里的包名到 (负责人, 整行)。"""
    return {m[1]: (m[2].strip(), m[0])
            for m in re.finditer(r"^\| `([\w-]+)` \|.*\| ([^|]*)\|$", text, re.M)}


def owners(root, found):
    def git(*args):
        return subprocess.check_output(["git", "-c", "core.quotepath=off", *args], cwd=root, text=True)

    if git("rev-parse", "--is-shallow-repository").strip() == "true":
        raise SystemExit("仓库是浅克隆，算不出负责人，先运行 git fetch --unshallow")
    # 工作区根上的包只看自己的源码和清单，不把下级包算进来。
    folders = {f"{folder}/src" if folder in ("client", "network") else folder: name
               for name, folder, _, _ in found}
    counts = {name: Counter() for name, *_ in found}
    for block in git("log", "--no-merges", "--name-only", "--format=%x00%an").split("\0")[1:]:
        author, *paths = block.splitlines()
        touched = set()
        for path in filter(None, paths):
            parts = path.split("/")
            hit = next((folders[p] for i in range(len(parts), 0, -1)
                        if (p := "/".join(parts[:i])) in folders), None)
            if hit:
                touched.add(hit)
        for name in touched:
            counts[name][AUTHORS.get(author, "")] += 1
    result = {}
    for name, count in counts.items():
        top = count.most_common(1)
        result[name] = top[0][0] if top and top[0][1] * 3 >= count.total() * 2 else ""
    return result


def render(found, owner):
    out = [HEADER]
    for title in DOMAINS:
        group = [p for p in found if domain(p[0]) == title]
        if not group:
            continue
        out.append(f"## {title}\n\n| 包 | 做什么 | 入口 | 负责人 |\n| --- | --- | --- | --- |")
        for name, folder, entry, text in group:
            link = f"[{entry.removeprefix(folder + '/')}](../{entry})" if entry else ""
            out.append(f"| `{name}` | {text} | {link} | {owner.get(name, '')} |")
        out.append("")
    return "\n".join(out)


def errors(root):
    """结构检查用：只核对有没有登记，不比对整份内容，避免并行改动互相卡住。"""
    found = packages(root)
    path = root / MAP
    listed = rows(path.read_text(encoding="utf-8")) if path.is_file() else {}
    for name, folder, entry, text in found:
        if not domain(name):
            yield (f"{name} 认不出领域，请在它的 Cargo.toml 里写 [package.metadata.code-map] "
                   f"domain = \"领域名\"，可选：{'、'.join(DOMAINS)}")
        if not text:
            yield f"{entry or folder} 顶部缺少 //! 说明"
        if name not in listed:
            yield f"{MAP} 缺少 {name}，请运行 python3 -B tools/code_map.py"
    for name in sorted(set(listed) - {p[0] for p in found}):
        yield f"{MAP} 里的 {name} 已不存在，请运行 python3 -B tools/code_map.py"


def search(found, query):
    path = Path(query).as_posix()
    inside = [p for p in found if path == p[1] or path.startswith(p[1] + "/")]
    if inside:
        return [max(inside, key=lambda p: len(p[1]))]
    word = query.lower()
    return [p for p in found if word in f"{p[0]} {p[3]} {domain(p[0])}".lower()]


def main(args):
    found = packages(ROOT)
    if args:
        hits = search(found, " ".join(args))
        for name, folder, entry, text in hits:
            print(f"{name}  {entry or folder}\n    [{domain(name)}] {text}")
        return 0 if hits else 1
    (ROOT / MAP).write_text(render(found, owners(ROOT, found)), encoding="utf-8", newline="\n")
    print(f"已写入 {MAP}，共 {len(found)} 个包。")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
