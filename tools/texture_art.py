"""`art/textures/` 里的平面贴图原件接进材质包生成（要 Pillow）。

原件按包放：`art/textures/<包名>/item/…`、`gui/`、`block/`、`colormaps/`、`font/`、`templates/`，
单独画的精度档放 `<包名>/sizes/<档>/item|block/`。每张是同名的 `.png` 或 `.bbmodel`，二选一。
文件在就以它为准；没改过的和脚本画的逐像素相同，什么都不会重写。约定见 `art/textures/README.md`。"""
import base64
import io
import json
from pathlib import Path

from PIL import Image

import texture_tiers
from texture_tiers import SIZES

ART = Path(__file__).resolve().parent.parent / "art/textures"
PACKS = ("default", "modern", "relief")
TEXTURE_KINDS = ("item", "block", "gui")  # 包里在 textures/ 下面的几类
OTHER_KINDS = ("colormaps", "font", "templates")
PNG_URL = "data:image/png;base64,"


class TextureError(ValueError):
    pass


def packed(key):
    """原件名 `item/apple`、`sizes/32/item/apple` → 包里的相对路径；放错目录返回 None。"""
    parts = key.split("/")
    prefix = []
    if parts[0] == "sizes" and len(parts) > 2 and parts[1] in SIZES:
        prefix, parts = parts[:2], parts[2:]
    if len(parts) != 2 or prefix and parts[0] not in ("block", "item"):
        return None
    if parts[0] in TEXTURE_KINDS:
        parts = ["textures", *parts]
    elif prefix or parts[0] not in OTHER_KINDS:
        return None
    return "/".join(prefix + parts) + ".png"


def key_of(relative):
    """包里的相对路径 → 原件名（`packed` 的反向）。"""
    return "/".join(p for p in relative.removesuffix(".png").split("/") if p != "textures")


def sources(pack, folder=None):
    """一个包的全部原件：原件名 → 文件。同名的 png 和 bbmodel 只能有一个。"""
    root = (folder or ART) / pack
    out = {}
    for path in sorted([*root.rglob("*.png"), *root.rglob("*.bbmodel")]):
        key = path.relative_to(root).with_suffix("").as_posix()
        if key in out:
            raise TextureError(f"{path.parent}: {path.stem} 同时有 .png 和 .bbmodel，只留一个")
        out[key] = path
    return out


def embedded(path):
    """工程文件里要进游戏的那张图：和文件同名的贴图，或唯一的一张。"""
    try:
        textures = json.loads(path.read_text("utf-8"))["textures"]
        named = [t for t in textures if t.get("name", "").removesuffix(".png") == path.stem]
        chosen = named or textures
        if len(chosen) != 1:
            raise TextureError(f"{path}: 要恰好一张贴图，或有一张和文件同名（现在有 {len(textures)} 张）")
        source = chosen[0].get("source") or ""
        if not source.startswith(PNG_URL):
            raise TextureError(f"{path}: 贴图没有存进工程文件，请在软件里另存一次")
        return base64.b64decode(source[len(PNG_URL):])
    except (KeyError, TypeError, ValueError) as error:
        raise error if isinstance(error, TextureError) else TextureError(f"{path}: 读不了这个工程文件（{error}）") from error


def read(path):
    try:
        data = embedded(path) if path.suffix == ".bbmodel" else path.read_bytes()
        with Image.open(io.BytesIO(data)) as image:
            if path.parent.name == "block" and path.stem.endswith("_m") and image.mode != "RGBA":
                raise TextureError(f"{path}: 材质图要有 RGBA 四个通道")
            return image.convert("RGBA")
    except OSError as error:
        raise TextureError(f"{path}: 读不了这张图（{error}）") from error


def same(path, image):
    if not path.exists():
        return False
    with Image.open(path) as old:
        return old.size == image.size and old.convert("RGBA").tobytes() == image.tobytes()


def _layer(found, size, changed=()):
    """选同档的单件。默认包 32、64 未另画的，只有小图改过才由小图放大。"""
    prefix = f"sizes/{size}/"
    exact = {k[len(prefix):]: (p, 1) for k, p in found.items() if k.startswith(prefix)}
    base = {}
    for key in changed:
        if key not in found or not key.startswith(("item/", "block/")):
            continue
        if key.endswith("_m") and key[:-2] in exact:
            continue  # 新色图不借用小档的旧材质
        base[key] = (found[key], int(size) // 16)
    return {**base, **exact}


def _write(out, picked, only, size=None, sparse=False):
    differ = set()
    for key, (path, k) in sorted(picked.items()):
        relative = packed(key)
        if relative is None or not only(key):
            continue
        image = read(path)
        if k > 1:
            target = (image.width * k, image.height * k)
            image = Image.merge("RGBA", [c.resize(target, Image.NEAREST) for c in image.split()])
        for error in texture_tiers.errors(key, image, size):
            raise TextureError(f"{path}: {error}")
        dest = out / relative
        if key.startswith("block/") and key.endswith("_m"):
            color = out / packed(key[:-2])
            if (sparse and key[:-2] not in picked) or not color.is_file():
                raise TextureError(f"{path}: 同档缺少颜色图 {color.name}")
            with Image.open(color) as original:
                if original.size != image.size:
                    raise TextureError(f"{path}: 材质图应与颜色图 {color.name} 同尺寸 {original.size}")
        different = not same(dest, image)
        if block_color(key) and key + "_m" not in picked and (different or sparse):
            # 单独换色不继承原画的凹凸轮廓。默认包先换色再按新图生成材质。
            (out / packed(key + "_m")).unlink(missing_ok=True)
        if different:
            dest.parent.mkdir(parents=True, exist_ok=True)
            image.save(dest, format="PNG")
            differ.add(key)
    return differ


def _all(key):
    return True


def clear(out, pack="default"):
    """生成前删掉原件对应的旧成品：「和脚本画的不一样」不能拿上一次盖上去的图来比。"""
    for key in sources(pack):
        if not key.startswith("sizes/") and (relative := packed(key)):
            (Path(out) / relative).unlink(missing_ok=True)


def overlay(out, pack="default", size=None, only=_all, changed=frozenset(), folder=None):
    """盖到生成好的包上，返回本次改动的根目录贴图名，供默认包的 32、64 档使用。

    默认包根目录是 16，写实包根目录保留原来的混合精度。无完整生成流程的档只写单独画过的图，
    其余由客户端沿用包内原图。单独传入非根目录的档时，out 是该档的输出目录。
    """
    out = Path(out)
    found = sources(pack, folder)
    if size is not None and (size != 16 or pack == "modern"):
        if str(size) not in SIZES:
            raise TextureError(f"没有 {size} 档")
        return _write(out, _layer(found, size, changed if pack == "default" else ()), only, size,
                      str(size) in texture_tiers.sparse_sizes(pack))
    root = {key: (path, 1) for key, path in found.items() if not key.startswith("sizes/")}
    differ = _write(out, root, only, 16 if pack == "default" else None)
    if only is _all:
        for tier in texture_tiers.sparse_sizes(pack):
            dest = out / "sizes" / tier
            picked = _layer(found, tier)
            _write(dest, picked, only, tier, sparse=True)
            # 此处只同步独立分档的生成物，不能清空默认包 32、64 档的脚本输出。
            for kind in ("block", "item"):
                for path in (dest / "textures" / kind).glob("*.png"):
                    if f"{kind}/{path.stem}" not in picked:
                        path.unlink()
    return differ


def block_color(key):
    """方块的颜色贴图（不含材质图）：要在算材质图和方块图标之前盖上。"""
    return key.startswith("block/") and not key.endswith("_m")
