#!/usr/bin/env python3
"""生成美术总目录网页：所有模型和贴图的小图、中文名、分类、搜索和工程文件下载。要 Pillow 和 numpy。

    python3 -B tools/art_catalog.py <输出目录>

画师不用自己跑：主干更新后由“美术总目录”工作流生成并发布。"""
import io
import json
import os
import sys
import zipfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import art_catalog_sources as sources
from art_preview import render

PAGE = Path(__file__).resolve().parent / "art_site/index.html"


def write(out, entry):
    """一项的下载文件和小图，返回网页要的那条记录。"""
    kind, stem, name, text, note, original = entry
    if note is None:
        file = f"files/{kind}/{stem}.bbmodel"
        (out / file).parent.mkdir(parents=True, exist_ok=True)
        (out / file).write_text(text, "utf-8")
    else:  # 带旁注的两个文件打成一个包
        file = f"files/{kind}/{stem}.zip"
        with zipfile.ZipFile(out / file, "w", zipfile.ZIP_DEFLATED) as pack:
            pack.writestr(f"{stem}.bbmodel", text)
            pack.writestr(f"{stem}.json", note)
    thumb = f"thumbs/{kind}/{stem}.png"
    try:
        model = json.loads(text)
        if kind == "textures":
            model["elements"] = []  # 平面贴图直接摆正面
        image = render(model)
    except (ValueError, KeyError, IndexError, TypeError, OSError) as error:  # 画不出小图不挡下载
        print(f"提示：{stem} 画不出小图：{error}", file=sys.stderr)
        image = render({})
    (out / thumb).parent.mkdir(parents=True, exist_ok=True)
    data = io.BytesIO()
    image.quantize(64).save(data, "PNG", optimize=False)
    (out / thumb).write_bytes(data.getvalue())
    return {"kind": kind, "id": stem, "name": name, "file": file, "thumb": thumb, "original": original}


def build(out, entries, workers=None):
    out = Path(out)
    entries = list(entries)
    for kind in {e[0] for e in entries}:
        (out / "files" / kind).mkdir(parents=True, exist_ok=True)
        (out / "thumbs" / kind).mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor(workers) as pool:
        items = list(pool.map(write, [out] * len(entries), entries, chunksize=8))
    order = list(sources.FOLDERS)
    items.sort(key=lambda i: (order.index(i["kind"]) if i["kind"] in order else len(order), i["id"]))
    kinds = {k: sources.FOLDERS.get(k, k) for k in order + sorted({i["kind"] for i in items} - set(order))}
    (out / "data.js").write_text(f"const KINDS = {json.dumps(kinds, ensure_ascii=False)};\n"
                                 f"const ADDON = {json.dumps(os.environ.get('MW_ADDON_URL', ''))};\n"
                                 f"const ITEMS = {json.dumps(items, ensure_ascii=False, separators=(',', ':'))};\n", "utf-8")
    (out / "index.html").write_bytes(PAGE.read_bytes())
    return items


def main(args):
    if len(args) != 1:
        sys.exit(__doc__)
    items = build(args[0], sources.entries())
    print(f"总目录 {len(items)} 项 → {args[0]}/index.html")


if __name__ == "__main__":
    main(sys.argv[1:])
