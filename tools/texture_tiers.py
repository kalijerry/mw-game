"""分档原件与单格、双格和动画条的尺寸约定。材质图是线性数据，不按透明图处理。"""
from pathlib import Path

from PIL import Image

from check_surfaces import channel_errors

SIZES = ("16", "32", "64", "128", "256")
DEFAULT = Path(__file__).resolve().parent.parent / "assets/packs/default/textures/block"


def sparse_sizes(pack):
    """由原件直接提供的覆盖层；默认 32 和 64 仍由完整生成流程接手。"""
    return {"default": ("128", "256"), "modern": SIZES}.get(pack, ())


def extent(key, size):
    """每张图对单格的倍数以默认包为准，保留两格宽的草叶和多帧动画。"""
    kind, name = key.split("/")
    if kind == "block":
        base = DEFAULT / (name.removesuffix("_m") + ".png")
        if base.is_file():
            with Image.open(base) as image:
                return tuple(side * size // 16 for side in image.size)
    return (size, size)


def errors(key, image, size):
    """对显式分档的贴图检查精确长宽。根目录的旧写实层仍允许较小的原图。"""
    if size and key.startswith(("block/", "item/")):
        expected = extent(key, int(size))
        if image.size != expected:
            yield f"{key}: {size} 档应为 {expected}，实际 {image.size}"
    if key.startswith("block/") and key.endswith("_m"):
        yield from channel_errors(image, key)


def check_sizes(pack, errors_out):
    """核对最终包（包括原件以外的输入），单独覆盖的颜色图可以没有材质图。"""
    for path in sorted((pack / "sizes").glob("*/textures/*/*.png")):
        size, _, kind, file = path.parts[-4:]
        key = f"{kind}/{path.stem}"
        if size not in SIZES or kind not in ("block", "item"):
            errors_out.append(f"{path}: 不支持这档或这类贴图")
            continue
        try:
            with Image.open(path) as image:
                if image.mode not in ("P", "RGBA"):
                    errors_out.append(f"{path}: PNG must be RGBA")
                errors_out.extend(f"sizes/{size}: {e}" for e in errors(key, image, size))
                if kind == "block" and path.stem.endswith("_m"):
                    color = path.with_name(file.removesuffix("_m.png") + ".png")
                    if not color.is_file():
                        errors_out.append(f"{path}: 同档缺少颜色图 {color.name}")
        except OSError as error:
            errors_out.append(f"{path}: {error}")
