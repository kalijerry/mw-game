"""32 像素下手工重画的图标。按轮廓认形状：和代表图标同一个剪影的 16 像素原稿都用同一种画法。

64 像素的包把这里的图放大。16 像素的原稿不受影响。"""
from pack_icons32_stock import fines, gear, ingot, plate, powder, rod, tube, wire
from pack_icons32_tools import axe, bucket, pickaxe, shovel

# （名字里的词，代表图标，画法）。名字和剪影都对上才算：电路板和金属板同是方片。
FORMS = (("ingot", "ingot_brass", ingot), ("plate", "plate_brass", plate), ("gear", "gear_brass", gear),
         ("rod", "rod_brass", rod), ("tube", "tube_brass", tube), ("wire", "wire_brass", wire),
         ("powder dust", "powder_brass", powder), ("fines", "fines_brass", fines), ("pick", "iron_pick", pickaxe),
         ("axe", "iron_axe", axe), ("shovel", "iron_shovel", shovel), ("bucket", "bucket", bucket))


def _shape(tile):
    return tile.getchannel("A").point(lambda a: 255 * (a > 0)).tobytes()


def drawn32(originals):
    """`originals`（名字 → 16 像素原稿）里有 32 像素画法的那些。"""
    out = {}
    for words, sample, form in FORMS:
        if sample not in originals:
            continue
        shape = _shape(originals[sample])
        for name, tile in originals.items():
            if set(words.split()) & set(name.split("_")) and _shape(tile) == shape:
                out[name] = form(tile)
    return out
