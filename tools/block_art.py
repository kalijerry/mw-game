"""`art/blocks/` 里的工程文件接进默认材质包。

每个 `<方块名>.bbmodel` 旁边有导出时写的 `<方块名>.json`，记着各张贴图原样的指纹：只有画过的贴图才顶替
脚本画的，没动过的照旧生成（很多贴图是几百个方块共用的）。各面用哪张贴图、立体方块的盒子以工程文件为准。"""
import base64
import copy
import hashlib
import io
import json
from pathlib import Path

from PIL import Image

ART = Path(__file__).resolve().parent.parent / "art/blocks"
PACK = Path(__file__).resolve().parent.parent / "assets/packs/default"
FACES = ("north", "south", "east", "west", "up", "down")
FINER = (32, 64)  # 另有单独画法时，工程文件里另存一张 `<贴图名>@32`、`@64`


class BlockError(ValueError):
    pass


def picture(texture):
    head, _, data = (texture.get("source") or "").partition(",")
    if head != "data:image/png;base64":
        raise BlockError(f"贴图 {texture['name']} 没有存进工程文件，请在软件里另存一次")
    return Image.open(io.BytesIO(base64.b64decode(data))).convert("RGBA")


def mark(image):
    """像素的指纹；软件另存时会重新压缩 PNG，所以不能比文件字节。"""
    return hashlib.sha1(repr(image.size).encode() + image.tobytes()).hexdigest()


def stem(texture):
    return texture["name"].removesuffix(".png")


def wide(name):
    """默认包里这张贴图是两格宽的叶簇、草片吗。看原图宽度，不看名字（整格树叶 `leaves` 是一格宽）。"""
    path = PACK / "textures/block" / f"{name}.png"
    if not path.exists():
        return False
    with Image.open(path) as image:
        return image.width == 32


def files(folder=ART):
    out = []
    for path in sorted(folder.glob("*.bbmodel")):
        note = path.with_suffix(".json")
        if not note.exists():
            raise BlockError(f"{path.name} 旁边缺 {note.name}；请用 block_model.py export 导出后再改")
        out.append((path.stem, json.loads(path.read_text("utf-8")), json.loads(note.read_text("utf-8"))))
    return out


def split(key):
    """`planks@32` → ("planks", 32)；默认档没有后缀。"""
    name, _, size = key.partition("@")
    return name, int(size) if size.isdigit() else None


def painted(folder=ART):
    """画过或新增的贴图：名字（可带 `@32`、`@64`）→ 原图。两个文件把同一张画得不一样就报错。"""
    out, owner = {}, {}
    for name, model, note in files(folder):
        for texture in model.get("textures", []):
            image = picture(texture)
            key = stem(texture)
            if note["textures"].get(key) == mark(image):
                continue
            base, size = split(key)
            across = 2 if wide(base) else 1
            sides = [s * across for s in ((size,) if size else (16, 32, 64))]
            if image.width not in sides:
                raise BlockError(f"{name}：贴图 {key} 宽要是 {sides}，现在是 {image.width}")
            if key in out and mark(out[key]) != mark(image):
                raise BlockError(f"{owner[key]} 和 {name} 把贴图 {key} 画得不一样")
            out[key], owner[key] = image, name
    return out


def scaled(name, image, size):
    across = 2 if wide(name) else 1
    return image.resize((size * across, image.height * size * across // image.width), Image.NEAREST)


def tiles(size, folder=ART):
    """`size` 这一档要换掉的贴图：默认档画过的缩放过来（像素画，用最近邻），这一档单独画过的优先。"""
    drawn = painted(folder)
    out = {key: scaled(key, image, size) for key, image in drawn.items() if split(key)[1] is None}
    out.update({split(key)[0]: image for key, image in drawn.items() if split(key)[1] == size})
    return out


def names(element, textures):
    out = {}
    for face, body in element.get("faces", {}).items():
        index = body.get("texture")
        if index is not None and index is not False:
            out[face] = textures[index]
    return out


def renamed(value, name):
    """换贴图名，保住染色和叠加层。"""
    return {**value, "texture": name} if isinstance(value, dict) else name


def plain(value):
    return value["texture"] if isinstance(value, dict) else value


def cube_faces(old, used):
    """整格方块的 `faces`：原来的写法能表达就照原样改名，否则写全。"""
    out = dict(old)
    for key in old:
        found = {used[f] for f in FACES if f in used and key == look_key(old, f)}
        if len(found) > 1:
            break
        if found:
            out[key] = renamed(old[key], found.pop())
    else:
        return out
    return {("front" if f == "north" else f): used[f] for f in FACES if f in used}


def look_key(faces, face):
    """这一面从 `faces` 的哪个键取贴图。"""
    wanted = ["front" if face == "north" else face, face, *(() if face in ("up", "down") else ("side",)), "all"]
    return next((k for k in wanted if k in faces), None)


def box_of(element, textures, extra, old):
    who = element.get("name") or element["uuid"]
    if any(abs(r) > 1e-4 for r in element.get("rotation") or ()):
        raise BlockError(f"{who}：方块的盒子不能转角度")
    ends = [min(element["from"][k], element["to"][k]) for k in range(3)], [max(element["from"][k], element["to"][k]) for k in range(3)]
    lo, hi = ([int(v) if v == int(v) else v for v in end] for end in ends)
    if any(v < 0 or v > 16 or v * 2 != int(v * 2) for v in (*lo, *hi)):
        raise BlockError(f"{who}：盒子要在 0 到 16 之内、按 0.5 对齐")
    used = names(element, textures)
    if len(used) < 6:
        raise BlockError(f"{who}：六个面都要贴图")
    if old and all(used[f] == plain(old["faces"].get(look_key(old["faces"], f))) for f in FACES):
        faces = old["faces"]
    else:
        common = max(used.values(), key=list(used.values()).count)
        faces = {"all": common, **{f: t for f, t in used.items() if t != common}}
    return {**extra, "from": lo, "to": hi, "faces": faces}


def entry(old, model, note):
    """方块表里的一项，按工程文件改过的样子。"""
    new = copy.deepcopy(old)
    textures = [stem(t) for t in model.get("textures", [])]
    elements = {e["uuid"]: e for e in model.get("elements", []) if e.get("export") is not False}
    if "faces" in new and note.get("cube") in elements:
        new["faces"] = cube_faces(new["faces"], names(elements[note["cube"]], textures))
    if "texture" in new and textures:
        first = next(iter(elements.values()), None)
        used = names(first, textures) if first else {}
        new["texture"] = renamed(new["texture"], next(iter(used.values()), new["texture"]))
    if "boxes" in note:
        before = new["parts"]["boxes"]
        known = note["boxes"]
        boxes = [box_of(e, textures, {k: v for k, v in before[known[u]].items() if k not in ("from", "to", "faces")} if u in known else {},
                        before[known[u]] if u in known else None)
                 for u, e in elements.items() if u != note.get("cube")]
        if not boxes or len(boxes) > 32:
            raise BlockError("立体方块要有 1 到 32 个盒子")
        new["parts"]["boxes"] = boxes
    return new


def table(blocks, folder=ART):
    """方块表套上 `art/blocks/` 的改动。"""
    out = dict(blocks)
    for name, model, note in files(folder):
        key = note.get("block", name)
        full = key if key in out else "base:" + key
        if full not in out:
            continue  # 别的功能组合下不登记的方块
        try:
            out[full] = entry(out[full], model, note)
        except (BlockError, KeyError, IndexError) as error:
            raise BlockError(f"{name}：{error}") from error
    return out
