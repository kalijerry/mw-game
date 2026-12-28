"""`art/textures/` 里的平面贴图原件接进材质包生成（要 Pillow）。

原件按包放：`art/textures/<包名>/item/…`、`gui/`、`block/`、`colormaps/`、`font/`、`templates/`，
默认包单独画的细尺寸放 `default/sizes/32|64/item|block/`。每张是同名的 `.png` 或 `.bbmodel`，二选一。
文件在就以它为准；没改过的和脚本画的逐像素相同，什么都不会重写。约定见 `art/textures/README.md`。"""
import base64
import io
import json
from pathlib import Path

from PIL import Image

ART = Path(__file__).resolve().parent.parent / "art/textures"
PACKS = ("default", "modern", "relief")
TEXTURE_KINDS = ("item", "block", "gui")  # 包里在 textures/ 下面的几类
OTHER_KINDS = ("colormaps", "font", "templates")
SIZES = ("32", "64")
PNG_URL = "data:image/png;base64,"


class TextureError(ValueError):
    pass


def packed(key):
    """原件名 `item/apple`、`sizes/32/item/apple` → 包里的相对路径；放错目录返回 None。"""
    parts = key.split("/")
    prefix = []
    if parts[0] == "sizes" and len(parts) > 2 and parts[1] in SIZES:
        prefix, parts = parts[:2], parts[2:]
    if len(parts) < 2:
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
            return image.convert("RGBA")
    except OSError as error:
        raise TextureError(f"{path}: 读不了这张图（{error}）") from error


def same(path, image):
    if not path.exists():
        return False
    with Image.open(path) as old:
        return old.size == image.size and old.convert("RGBA").tobytes() == image.tobytes()


def overlay(out, pack="default", size=16, only=lambda key: True, changed=frozenset(), folder=None):
    """把原件盖到生成好的包 `out` 上，返回和脚本画的不一样的原件名。

    默认包生成 32、64 时用 `sizes/<档>/` 下单独画的原件；没单独画、而 16 那张改过的
    （名字在 `changed` 里），由 16 的原件放大。"""
    found = sources(pack, folder)
    scale = size // 16 if pack == "default" else 1
    if scale == 1:
        picked = {k: (p, 1) for k, p in found.items() if not k.startswith("sizes/")}
    else:
        picked = {k: (found[k], scale) for k in changed if k in found and k.split("/")[0] in ("item", "block")}
        prefix = f"sizes/{size}/"
        picked.update({k.removeprefix(prefix): (p, 1) for k, p in found.items() if k.startswith(prefix)})
    differ = set()
    for key, (path, k) in sorted(picked.items()):
        relative = packed(key)
        if relative is None or not only(key):
            continue
        image = read(path)
        if k > 1:
            image = image.resize((image.width * k, image.height * k), Image.NEAREST)
        dest = Path(out) / relative
        if not same(dest, image):
            dest.parent.mkdir(parents=True, exist_ok=True)
            image.save(dest, format="PNG")
            differ.add(key)
    return differ


def block_color(key):
    """方块的颜色贴图（不含材质图）：要在算材质图和方块图标之前盖上。"""
    return key.startswith("block/") and not key.endswith("_m")
