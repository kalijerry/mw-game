"""Default pack player figure part tables and skeletons in 1/40-block units.

Writes `models/players.json` matching the client's three built-in outfits.
Coordinate system: feet at origin, +X right, front faces -Z, height 72 (1.8 blocks).
"""
import json
from pathlib import Path

_BONES = {
    "hips": {"parent": None, "pivot": [0, 31, 0]},
    "torso": {"parent": "hips", "pivot": [0, 33, 0]},
    "head": {"parent": "torso", "pivot": [0, 55, 0]},
    "arm_l": {"parent": "torso", "pivot": [-11.5, 53, 0]},
    "arm_r": {"parent": "torso", "pivot": [11.5, 53, 0]},
    "fore_l": {"parent": "arm_l", "pivot": [-11.8, 42, 0]},
    "fore_r": {"parent": "arm_r", "pivot": [11.8, 42, 0]},
    "thigh_l": {"parent": "hips", "pivot": [-4.5, 31, 0]},
    "thigh_r": {"parent": "hips", "pivot": [4.5, 31, 0]},
    "shin_l": {"parent": "thigh_l", "pivot": [-4.5, 16.5, 0]},
    "shin_r": {"parent": "thigh_r", "pivot": [4.5, 16.5, 0]},
}

_MIRROR = {
    "arm_l": "arm_r",
    "fore_l": "fore_r",
    "thigh_l": "thigh_r",
    "shin_l": "shin_r",
}


def _part(name, parent, lo, hi, texture, faces=None, glow=False):
    entry = {"name": name, "parent": parent, "from": list(lo), "to": list(hi), "texture": texture}
    if faces:
        entry["faces"] = dict(faces)
    if glow:
        entry["glow"] = True
    return entry


def _pair(name, left_bone, lo, hi, texture):
    right_bone = _MIRROR.get(left_bone, left_bone)
    return [
        _part(f"{name}_l", left_bone, [-hi[0], lo[1], lo[2]], [-lo[0], hi[1], hi[2]], texture),
        _part(f"{name}_r", right_bone, lo, hi, texture),
    ]


def _body(include_head):
    parts = [
        *_pair("thigh", "thigh_l", [0.6, 16, -3.4], [7.8, 32, 3.4], "pants"),
        *_pair("shin", "shin_l", [1, 5, -3.1], [7.4, 17, 3.1], "pants"),
        *_pair("boot", "shin_l", [0.6, 0, -5.2], [8, 6, 3.6], "boot"),
        _part("hips", "hips", [-7.8, 30, -4.2], [7.8, 36.5, 4.2], "pants"),
        _part("waist", "torso", [-7.4, 36, -4], [7.4, 44, 4], "coat"),
        _part("chest", "torso", [-8.8, 43, -4.8], [8.8, 55, 4.8], "coat",
              faces={"front": "coat_front", "back": "coat_back"}),
        _part("neck", "torso", [-2.6, 54.5, -2.6], [2.6, 58, 2.6], "skin"),
    ]
    if include_head:
        parts.append(_part("head", "head", [-6.4, 57, -6.4], [6.4, 69.6, 6.4], "skin", faces={"front": "face"}))
    parts += [
        *_pair("arm", "arm_l", [9, 42.5, -2.9], [14.4, 55, 2.9], "sleeve"),
        *_pair("forearm", "fore_l", [9.3, 33, -2.6], [14.2, 43, 2.6], "sleeve"),
        *_pair("glove", "fore_l", [9.5, 28, -2.4], [14, 33.5, 2.4], "glove"),
    ]
    return parts


def _smith():
    return _body(True) + [
        _part("hair_top", "head", [-6.9, 68.4, -6.9], [6.9, 72, 7], "hair"),
        _part("hair_back", "head", [-6.9, 60.5, 3.6], [6.9, 68.4, 7], "hair"),
        *_pair("hair_side", "head", [6.2, 63, -2], [6.9, 68.4, 3.6], "hair"),
        _part("goggle_strap", "head", [-7.2, 67, -7.2], [7.2, 68.8, 7.3], "glove"),
        *_pair("goggle_frame", "head", [0.9, 66.2, -8.3], [5, 69.6, -7], "metal"),
        *_pair("goggle_lens", "head", [1.7, 66.9, -8.6], [4.2, 68.9, -8.2], "lens"),
        *_pair("shoulder_tab", "torso", [4.2, 53.6, -5.1], [8.9, 56, 5.1], "accent"),
        _part("belt", "torso", [-7.9, 35.6, -4.5], [7.9, 38.4, 4.5], "glove"),
        _part("buckle", "torso", [-2, 35.4, -5.1], [2, 38.6, -4.4], "metal"),
        _part("tool_pouch", "hips", [7.6, 28, -2.6], [10.6, 35.5, 2.8], "pack"),
        *_pair("cuff", "fore_l", [9, 38.6, -3.1], [14.6, 41.4, 3.1], "accent"),
        *_pair("knee_pad", "shin_l", [1.4, 13.5, -4.2], [7, 19, -3], "metal"),
        *_pair("boot_cuff", "shin_l", [0.8, 5.4, -3.7], [7.8, 7.4, 3.7], "glove"),
    ]


def _ranger():
    return _body(True) + [
        _part("hair_top", "head", [-6.9, 68, -6.9], [6.9, 71.8, 7], "hair"),
        _part("hair_back", "head", [-6.9, 59, 3.4], [6.9, 68, 7], "hair"),
        *_pair("hair_side", "head", [6.2, 61, -2.4], [6.9, 68, 3.4], "hair"),
        _part("ponytail", "head", [-2.2, 56, 7], [2.2, 66, 9.6], "hair"),
        _part("scarf", "torso", [-5.8, 53, -5.8], [5.8, 58.4, 5.6], "accent"),
        _part("scarf_tail", "torso", [1.2, 44, -6], [5, 53.4, -4.9], "accent"),
        _part("coat_tail_back", "hips", [-8.6, 19, 3.2], [8.6, 37, 5.2], "coat"),
        *_pair("coat_tail_side", "hips", [7.4, 21, -4.4], [9, 37, 3.2], "coat"),
        _part("belt", "torso", [-7.9, 36, -4.5], [7.9, 38.6, 4.5], "glove"),
        _part("buckle", "torso", [-1.8, 35.8, -5], [1.8, 38.8, -4.4], "metal"),
        _part("backpack", "torso", [-6.8, 39, 4.8], [6.8, 52, 10.4], "pack"),
        _part("bedroll", "torso", [-8.4, 52, 4.6], [8.4, 56.6, 10], "accent"),
        *_pair("pack_strap", "torso", [4.6, 44, -5.3], [6.6, 55.4, 5.3], "glove"),
        *_pair("boot_shaft", "shin_l", [0.8, 5, -3.7], [7.8, 14, 3.7], "boot"),
        *_pair("boot_cuff", "shin_l", [0.6, 13, -3.9], [8, 15.4, 3.9], "glove"),
    ]


def _suit():
    return _body(False) + [
        _part("helmet", "head", [-7.2, 56.6, -7], [7.2, 72, 7.4], "coat", faces={"front": "metal"}),
        _part("visor", "head", [-5.8, 60.6, -7.8], [5.8, 68, -6.9], "lens", glow=True),
        *_pair("ear_pod", "head", [7, 61.5, -2.6], [8.4, 67, 2.6], "accent"),
        _part("chest_plate", "torso", [-7.6, 45, -6.2], [7.6, 54, -4.6], "coat"),
        _part("chest_core", "torso", [-1.6, 48, -6.7], [1.6, 51.2, -6.1], "lens", glow=True),
        *_pair("pauldron", "arm_l", [8.8, 49.6, -3.8], [16, 57, 3.8], "coat"),
        *_pair("bracer", "fore_l", [8.9, 33.4, -3.2], [14.8, 39.6, 3.2], "coat"),
        *_pair("greave", "shin_l", [0.7, 6, -4.1], [7.7, 17.6, -2.6], "coat"),
        *_pair("thigh_plate", "thigh_l", [6.6, 21, -2.6], [8.4, 30, 2.6], "coat"),
        _part("belt", "torso", [-7.9, 35.6, -4.4], [7.9, 38, 4.4], "accent"),
        _part("power_pack", "torso", [-6, 39.5, 4.7], [6, 53.5, 8.6], "pack"),
        _part("pack_light_l", "torso", [-4.2, 42, 8.5], [-2.6, 51, 9], "lens", glow=True),
        _part("pack_light_r", "torso", [2.6, 42, 8.5], [4.2, 51, 9], "lens", glow=True),
    ]


def player_models():
    """Returns the full `models/players.json` document."""
    return {
        "format": 1,
        "unit": 40,
        "models": {
            "smith": {"bones": _BONES, "parts": _smith()},
            "ranger": {"bones": _BONES, "parts": _ranger()},
            "suit": {"bones": _BONES, "parts": _suit()},
        },
    }


def write_player_models(out):
    """生成基础人物，并随包分发手写的衣橱原稿。"""
    dest = Path(out) / "models" / "players.json"
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(json.dumps(player_models(), indent=2) + "\n", encoding="utf-8")
    # 和手绘贴图一样，默认包中的造型与动画文件本身就是原稿。就地生成时不重写。
    source = Path(__file__).resolve().parent.parent / "assets/packs/default/models/wardrobe.json"
    wardrobe = dest.with_name("wardrobe.json")
    if wardrobe.resolve() != source.resolve():
        wardrobe.write_bytes(source.read_bytes())
