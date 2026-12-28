"""读写两边共用的小东西。"""
import re

# 超过这么多个元素时，同一组里的零件并成一个物体，大模型才不卡。
MERGE_OVER = 1500
FPS = 100
UNIT = "mw_part"  # 面属性：原件里第几个元素（从 1 起，0 是新做的）


def bare(name):
    """去掉 Blender 给重名加的 `.001`。"""
    return re.sub(r"\.\d{3}$", "", name or "")


def marks(name):
    return re.findall(r"\[[^\]]+\]", name or "")


def plain(name):
    return re.sub(r"\s*\[[^\]]+\]", "", name or "").strip()


def stem(name):
    return re.sub(r"\.png$", "", name or "")
