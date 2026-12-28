#!/usr/bin/env python3
"""平面贴图（物品图标、界面、方块贴图、材质图、色图）和建模软件工程文件互转（要 Pillow）。

    python3 -B tools/texture_model.py export <选择>…          # 写到 art/textures/，已有的不覆盖
    python3 -B tools/texture_model.py export --png <选择>…    # 要 PNG（给只用画图软件的画师）
    python3 -B tools/texture_model.py check                   # art/textures/ 能不能进游戏
    python3 -B tools/texture_model.py tiers modern/block/stone # 分档查来源和成品

选择可以是整包 `default`、目录 `default/item`、单张 `default/gui/button`，或带 `*` 的写法
`'default/block/oak_*'`。用法见 `art/textures/README.md`。"""
import base64
import fnmatch
import json
import shutil
import sys
import tempfile
import uuid
from pathlib import Path

from PIL import Image

import block_art
import texture_art
import texture_tiers
from check_pack import check_pack
from pack_tables import read_blocks

PACKS = Path(__file__).resolve().parent.parent / "assets/packs"
# 这些物品贴图是生物和人物的皮，原件跟着 `art/creatures/`、`art/players/` 走。
SKINS = ("item/creature_", "item/player_")


def shipped(pack, folder=PACKS):
    """包里能当原件的全部贴图：原件名 → 文件。"""
    root = folder / pack
    out = {}
    for pattern in ("textures/*/*.png", "sizes/*/textures/*/*.png", "colormaps/*.png", "font/*.png", "templates/*.png"):
        for path in root.glob(pattern):
            out[texture_art.key_of(path.relative_to(root).as_posix())] = path
    return out


def carried(folder=PACKS):
    """方块工程文件已经带着的贴图名：原件在 `art/blocks/`，整批导出时跳过。"""
    names = set()

    def walk(value):
        if isinstance(value, str):
            names.add(value)
        elif isinstance(value, dict):
            walk(value.get("texture"))

    for look in read_blocks(folder / "default").values():
        for face in look.get("faces", {}).values():
            walk(face)
        walk(look.get("texture"))
        for box in look.get("parts", {}).get("boxes", []):
            for face in box.get("faces", {}).values():
                walk(face)
    return names


def owned_elsewhere(key, names):
    base = key.split("/", 2)[-1] if key.startswith("sizes/") else key
    return base.startswith(SKINS) or base.startswith("block/") and base.removeprefix("block/").removesuffix("_m") in names


def select(selector, keys):
    """`default/…` 之后那段挑中的原件名。细尺寸只有写明 `sizes` 才算进来。"""
    wanted = [k for k in keys if "sizes" in selector.split("/") or not k.startswith("sizes/")]
    if not selector:
        return wanted
    if selector in keys:
        return [selector]
    return [k for k in wanted if k.startswith(selector + "/") or fnmatch.fnmatchcase(k, selector)]


def project(name, png):
    """只有一张贴图的工程文件：一块贴着它的薄片，可以直接在上面画。"""
    with Image.open(png) as image:
        width, height = image.size
    data = png.read_bytes()
    tall = 16 * height / width
    tall = int(tall) if tall == int(tall) else tall
    uid = lambda what: str(uuid.uuid5(uuid.NAMESPACE_OID, f"texture/{name}/{what}"))
    face = {"uv": [0, 0, width, height], "texture": 0}
    none = {"uv": [0, 0, 0, 0], "texture": None}
    plane = {"uuid": uid("plane"), "name": name, "type": "cube", "box_uv": False, "from": [0, 0, 8], "to": [16, tall, 8],
             "origin": [8, 8, 8], "faces": {f: face if f in ("north", "south") else none for f in block_art.FACES}}
    texture = {"uuid": uid("texture"), "id": "0", "name": name + ".png", "width": width, "height": height,
               "uv_width": width, "uv_height": height, "source": texture_art.PNG_URL + base64.b64encode(data).decode()}
    return {"meta": {"format_version": "5.0", "model_format": "free", "box_uv": False}, "name": name,
            "resolution": {"width": width, "height": height}, "elements": [plane],
            "outliner": [plane["uuid"]], "groups": [], "textures": [texture]}


def export(selectors, png=False, folder=None, packs=PACKS):
    """返回 (新写的文件数, 已经有原件的, 归别的原件管的)。"""
    folder = folder or texture_art.ART
    names = carried(packs)
    written = kept = elsewhere = 0
    for selector in selectors:
        pack, _, rest = selector.strip("/").removesuffix(".png").partition("/")
        if pack not in texture_art.PACKS:
            raise texture_art.TextureError(f"选择要以 {'、'.join(texture_art.PACKS)} 开头：{selector}")
        files = shipped(pack, packs)
        picked = select(rest, sorted(files))
        if not picked:
            raise texture_art.TextureError(f"{selector} 没有挑中任何贴图")
        have = texture_art.sources(pack, folder)
        # 方块工程带颜色图，不带材质图。点名取 _m 时允许单独导出，整包仍沿用原有分工。
        surfaces = rest.startswith("block/") and rest.endswith("_m")
        for key in picked:
            if pack == "default" and not surfaces and not key.startswith("sizes/") and owned_elsewhere(key, names):
                elsewhere += 1
            elif key in have:
                kept += 1
            else:
                dest = folder / pack / (key + (".png" if png else ".bbmodel"))
                dest.parent.mkdir(parents=True, exist_ok=True)
                if png:
                    shutil.copyfile(files[key], dest)
                else:
                    text = json.dumps(project(dest.stem, files[key]), separators=(",", ":"))
                    dest.write_text(text + "\n", "utf-8")
                have[key] = dest
                written += 1
    return written, kept, elsewhere


def conflicts(found):
    """同一张方块贴图在方块工程文件和这里画得不一样。"""
    out = []
    for key, image in block_art.painted().items():
        name, _, size = key.partition("@")  # 方块文件里单独画的细尺寸记成 `名@32`
        path = found.get((f"sizes/{size}/" if size else "") + "block/" + name)
        if path:
            flat = texture_art.read(path)
            resized = image.resize(flat.size, Image.NEAREST)
            if flat.tobytes() != resized.tobytes():
                out.append(f"贴图 {name} 在 art/blocks/ 和 {path} 里画得不一样，只留一处")
    return out


def check(folder=None, packs=PACKS):
    """返回 (错误, 提示, 原件数)。只拦游戏读不了的和放错地方的。"""
    folder = folder or texture_art.ART
    errors, notes, count = [], [], 0
    stray = [p for p in folder.glob("*") if p.is_dir() and p.name not in texture_art.PACKS]
    errors += [f"{p}: 没有叫 {p.name} 的材质包" for p in stray]
    for pack in texture_art.PACKS:
        try:
            found = texture_art.sources(pack, folder)
        except texture_art.TextureError as error:
            errors.append(str(error))
            continue
        if not found:
            continue
        known = shipped(pack, packs)
        readable = True
        for key, path in found.items():
            count += 1
            base = key
            sized = key.startswith("sizes/")
            if (texture_art.packed(key) is None or sized and
                    (pack == "relief" or pack == "default" and key.startswith("sizes/16/"))):
                errors.append(f"{path}: 放错目录了，游戏读不到")
                readable = False
                continue
            try:
                image = texture_art.read(path)
                if sized:
                    _, size, base = key.split("/", 2)
                    for error in texture_tiers.errors(base, image, size):
                        raise texture_art.TextureError(f"{path}: {error}")
                    if base.startswith("block/") and base.endswith("_m") and key[:-2] not in found:
                        if size in texture_tiers.sparse_sizes(pack) or key[:-2] not in known:
                            raise texture_art.TextureError(f"{path}: 同档缺少颜色图 {base[:-2]}")
            except texture_art.TextureError as error:
                errors.append(str(error))
                readable = False
                continue
            if key not in known and base not in known:
                notes.append(f"{path}: 包里原来没有这张，要程序用到它才看得见")
        if not readable:
            continue
        if pack == "default":
            errors += conflicts(found)
        # 盖到包的拷贝上跑一遍游戏资源检查，只报原件带来的新问题。
        with tempfile.TemporaryDirectory() as tmp:
            copy = Path(tmp) / pack
            shutil.copytree(packs / pack, copy, ignore=shutil.ignore_patterns("sounds", "sizes"))
            before = set(check_pack(copy))
            try:
                texture_art.overlay(copy, pack, folder=folder)
            except texture_art.TextureError as error:
                errors.append(str(error))
                continue
            errors += [f"{pack}: {e}" for e in check_pack(copy) if e not in before]
    return errors, notes, count


def tiers(selector, folder=None, packs=PACKS):
    """逐档列出同名色图及材质图的原件路径和生成后的实际读取位置。"""
    pack, _, key = selector.partition("/")
    if pack not in ("default", "modern") or not key.startswith(("block/", "item/")) or not texture_art.packed(key):
        raise texture_art.TextureError("请输入 default/block/stone 这样的包名、种类和贴图名")
    found = texture_art.sources(pack, folder)
    key = key.removesuffix("_m") if key.startswith("block/") else key
    root = packs / pack
    for size in texture_art.SIZES:
        prefix = f"sizes/{size}/"
        specific = prefix + key
        for which in ([key, key + "_m"] if key.startswith("block/") else [key]):
            art = found.get(prefix + which)
            color = root / texture_art.packed(specific)
            loaded = prefix + which if color.exists() else which
            final = root / texture_art.packed(loaded)
            if art:
                source = art.relative_to(folder or texture_art.ART).as_posix()
            elif specific in found:
                source = "此档未单独画材质"
            elif pack == "default" and size in ("32", "64"):
                source = "脚本生成或沿用改过的 16 档"
            elif which in found:
                source = found[which].relative_to(folder or texture_art.ART).as_posix()
            else:
                source = "根目录生成图或下层包"
            target = final.relative_to(packs).as_posix() if final.is_file() else "无对应成品"
            yield f"{size:>3} {which}  {source}  →  {target}"


def main(args):
    try:
        if args[:1] == ["export"] and [a for a in args[1:] if a != "--png"]:
            written, kept, elsewhere = export([a for a in args[1:] if a != "--png"], "--png" in args)
            print(f"写了 {written} 个原件；{kept} 个已经有原件没覆盖；{elsewhere} 个归方块或生物原件管，跳过")
        elif len(args) == 2 and args[0] == "tiers":
            for line in tiers(args[1]):
                print(line)
        elif args == ["check"]:
            errors, notes, count = check()
            for note in notes:
                print("提示 " + note)
            for error in errors:
                print("错误 " + error)
            print(f"{count} 个原件，{len(errors)} 处错误")
            return 1 if errors else 0
        else:
            sys.exit(__doc__)
    except texture_art.TextureError as error:
        sys.exit(str(error))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
