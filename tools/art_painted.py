"""画师在 `art/` 里画过的贴图名。画风类检查跳过它们：画师怎么画不受限。要 Pillow。"""
import block_art
import rig_art


def names():
    return {block_art.split(key)[0] for key in block_art.painted()} | set(rig_art.tiles()) | set(rig_art.sheet_tiles())
