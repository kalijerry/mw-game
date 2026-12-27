"""Default pack creature part tables and skeletons in 1/40-block units.

Writes `models/creatures.json` matching the client's built-in creature models.
Coordinate system: feet at origin, +X right, front faces -Z.
"""
import json
from pathlib import Path

from pack_creature_plans import build
from pack_fauna import records, tiles, write_names


def _bones(neck, tail, hip, front, back, wing_y=44.0):
    return {
        "body": {"parent": None, "pivot": [0, 0, 0]},
        "head": {"parent": "body", "pivot": [0, neck[0], neck[1]]},
        "tail": {"parent": "body", "pivot": [0, tail[0], tail[1]]},
        "leg_fl": {"parent": "body", "pivot": [0, hip, front]},
        "leg_fr": {"parent": "body", "pivot": [0, hip, front]},
        "leg_bl": {"parent": "body", "pivot": [0, hip, back]},
        "leg_br": {"parent": "body", "pivot": [0, hip, back]},
        "wing_l": {"parent": "body", "pivot": [-7, wing_y, 0]},
        "wing_r": {"parent": "body", "pivot": [7, wing_y, 0]},
        "orbit": {"parent": "body", "pivot": [0, 0, 0]},
    }


def _part(name, parent, lo, hi, texture, glow=False):
    entry = {"name": name, "parent": parent, "from": list(lo), "to": list(hi), "texture": texture}
    if glow:
        entry["glow"] = True
    return entry


def _parts(rows):
    return [_part(*row) for row in rows]


_HOUND = _parts([
    ("leg_fl_upper", "leg_fl", [-8, 8, -13], [-3, 18, -7], "coat"),
    ("leg_fl_lower", "leg_fl", [-7.5, 2.5, -12], [-3.5, 8, -8], "under"),
    ("leg_fl_paw", "leg_fl", [-8, 0, -14], [-3, 3, -7.5], "dark"),
    ("leg_fr_upper", "leg_fr", [3, 8, -13], [8, 18, -7], "coat"),
    ("leg_fr_lower", "leg_fr", [3.5, 2.5, -12], [7.5, 8, -8], "under"),
    ("leg_fr_paw", "leg_fr", [3, 0, -14], [8, 3, -7.5], "dark"),
    ("leg_bl_upper", "leg_bl", [-8, 8, 7], [-3, 19, 14], "coat"),
    ("leg_bl_lower", "leg_bl", [-7.5, 2.5, 9], [-3.5, 8, 13], "under"),
    ("leg_bl_paw", "leg_bl", [-8, 0, 7], [-3, 3, 13.5], "dark"),
    ("leg_br_upper", "leg_br", [3, 8, 7], [8, 19, 14], "coat"),
    ("leg_br_lower", "leg_br", [3.5, 2.5, 9], [7.5, 8, 13], "under"),
    ("leg_br_paw", "leg_br", [3, 0, 7], [8, 3, 13.5], "dark"),
    ("chest", "body", [-7.5, 14, -14], [7.5, 28, -1], "coat"),
    ("waist", "body", [-6, 16, -1], [6, 26, 13], "coat"),
    ("belly", "body", [-5.5, 12.5, -12], [5.5, 14.5, -2], "under"),
    ("harness", "body", [-7.7, 23, -4], [7.7, 28.4, 5], "accent"),
    ("satchel", "body", [7, 18, -3], [9.5, 25, 4], "accent"),
    ("neck", "head", [-5, 24, -17], [5, 32, -10], "coat"),
    ("collar", "head", [-5.4, 25, -16], [5.4, 28, -11], "accent"),
    ("tag", "head", [-1.5, 22, -17], [1.5, 25.5, -16], "trim"),
    ("skull", "head", [-6.5, 28, -24], [6.5, 39, -13], "coat"),
    ("snout", "head", [-3.5, 28, -30], [3.5, 33, -24], "under"),
    ("nose", "head", [-1.8, 31.5, -31], [1.8, 33.8, -29.5], "dark"),
    ("eye_l", "head", [-4.8, 34, -24.5], [-2, 36.5, -24], "dark"),
    ("eye_r", "head", [2, 34, -24.5], [4.8, 36.5, -24], "dark"),
    ("ear_l", "head", [-7, 38, -19], [-3, 44, -15], "coat"),
    ("ear_r", "head", [3, 38, -19], [7, 44, -15], "coat"),
    ("ear_tip_l", "head", [-6, 43, -18.5], [-4, 47, -15.5], "dark"),
    ("ear_tip_r", "head", [4, 43, -18.5], [6, 47, -15.5], "dark"),
    ("tail_base", "tail", [-2, 24, 12], [2, 28, 22], "coat"),
    ("tail_tip", "tail", [-1.8, 25, 21], [1.8, 29, 27], "under"),
])

_DAIRY = _parts([
    ("leg_fl", "leg_fl", [-13, 4, -21], [-6, 23, -13], "coat"),
    ("hoof_fl", "leg_fl", [-13.2, 0, -21.2], [-5.8, 4, -12.8], "dark"),
    ("leg_fr", "leg_fr", [6, 4, -21], [13, 23, -13], "coat"),
    ("hoof_fr", "leg_fr", [5.8, 0, -21.2], [13.2, 4, -12.8], "dark"),
    ("leg_bl", "leg_bl", [-13, 4, 11], [-6, 23, 19], "coat"),
    ("hoof_bl", "leg_bl", [-13.2, 0, 10.8], [-5.8, 4, 19.2], "dark"),
    ("leg_br", "leg_br", [6, 4, 11], [13, 23, 19], "coat"),
    ("hoof_br", "leg_br", [5.8, 0, 10.8], [13.2, 4, 19.2], "dark"),
    ("torso", "body", [-13, 20, -23], [13, 43, 21], "coat"),
    ("spot_fl", "body", [-13.3, 30, -12], [-12.8, 43.3, 4], "accent"),
    ("spot_r", "body", [12.8, 24, 2], [13.3, 38, 17], "accent"),
    ("spot_bl", "body", [-13.3, 22, 9], [-12.8, 31, 19], "accent"),
    ("spot_top", "body", [-4, 42.8, -2], [10, 43.3, 16], "accent"),
    ("udder", "body", [-7, 16, 3], [7, 21, 15], "under"),
    ("teat_l", "body", [-5, 14, 5], [-3, 16.5, 7], "under"),
    ("teat_r", "body", [3, 14, 5], [5, 16.5, 7], "under"),
    ("head", "head", [-8, 33, -35], [8, 49, -22], "coat"),
    ("muzzle", "head", [-7, 32, -40], [7, 40, -34], "under"),
    ("nostril_l", "head", [-4.5, 36, -40.5], [-2, 38, -40], "dark"),
    ("nostril_r", "head", [2, 36, -40.5], [4.5, 38, -40], "dark"),
    ("eye_l", "head", [-6.5, 42, -35.5], [-3.5, 45, -35], "dark"),
    ("eye_r", "head", [3.5, 42, -35.5], [6.5, 45, -35], "dark"),
    ("blaze", "head", [-2.5, 43, -35.3], [2.5, 49.3, -35], "accent"),
    ("horn_l", "head", [-10, 47, -30], [-7, 54, -27], "trim"),
    ("horn_r", "head", [7, 47, -30], [10, 54, -27], "trim"),
    ("ear_l", "head", [-14, 42, -28], [-8, 46, -25], "accent"),
    ("ear_r", "head", [8, 42, -28], [14, 46, -25], "accent"),
    ("tail", "tail", [-1.5, 24, 21], [1.5, 42, 24], "coat"),
    ("tail_tuft", "tail", [-2.5, 17, 20.5], [2.5, 25, 25], "dark"),
])

_SADDLE = _parts([
    ("saddle_blanket", "body", [-13.6, 34, -10], [13.6, 44, 6], "trim"),
    ("saddle_seat", "body", [-8, 43.5, -9], [8, 46.5, 5], "dark"),
    ("saddle_cantle", "body", [-7, 46, 3], [7, 49, 6], "dark"),
    ("bridle", "head", [-8.3, 38, -33], [8.3, 40.5, -31], "dark"),
])

_FOWL = _parts([
    ("leg_l", "leg_fl", [-4, 1, -1], [-2, 8, 1], "accent"),
    ("foot_l", "leg_fl", [-5, 0, -4], [-1, 1.5, 1.5], "accent"),
    ("leg_r", "leg_fr", [2, 1, -1], [4, 8, 1], "accent"),
    ("foot_r", "leg_fr", [1, 0, -4], [5, 1.5, 1.5], "accent"),
    ("body", "body", [-6, 7, -7], [6, 18, 8], "coat"),
    ("belly", "body", [-5, 6, -5], [5, 8, 6], "under"),
    ("tail", "tail", [-4, 13, 7], [4, 21, 11], "coat"),
    ("tail_plume", "tail", [-2.5, 18, 9], [2.5, 25, 12], "dark"),
    ("wing_l", "wing_l", [-8, 9, -4], [-6, 16, 6], "under"),
    ("wing_l_tip", "wing_l", [-7.8, 10, 6], [-6.2, 14, 9], "dark"),
    ("wing_r", "wing_r", [6, 9, -4], [8, 16, 6], "under"),
    ("wing_r_tip", "wing_r", [6.2, 10, 6], [7.8, 14, 9], "dark"),
    ("head", "head", [-3.5, 15, -10], [3.5, 26, -4], "coat"),
    ("beak", "head", [-1.8, 19.5, -14], [1.8, 22, -10], "accent"),
    ("wattle", "head", [-1, 15.5, -11.5], [1, 19.5, -10], "trim"),
    ("comb", "head", [-1, 26, -9], [1, 29.5, -5], "trim"),
    ("eye_l", "head", [-3.8, 22, -9], [-3.4, 24, -7], "dark"),
    ("eye_r", "head", [3.4, 22, -9], [3.8, 24, -7], "dark"),
])

_FLEECE = _parts([
    ("leg_fl", "leg_fl", [-7.5, 3.5, -12], [-3, 16, -7.5], "under"),
    ("hoof_fl", "leg_fl", [-7.8, 0, -12.3], [-2.7, 3.5, -7.2], "dark"),
    ("leg_fr", "leg_fr", [3, 3.5, -12], [7.5, 16, -7.5], "under"),
    ("hoof_fr", "leg_fr", [2.7, 0, -12.3], [7.8, 3.5, -7.2], "dark"),
    ("leg_bl", "leg_bl", [-7.5, 3.5, 7], [-3, 16, 11.5], "under"),
    ("hoof_bl", "leg_bl", [-7.8, 0, 6.7], [-2.7, 3.5, 11.8], "dark"),
    ("leg_br", "leg_br", [3, 3.5, 7], [7.5, 16, 11.5], "under"),
    ("hoof_br", "leg_br", [2.7, 0, 6.7], [7.8, 3.5, 11.8], "dark"),
    ("torso", "body", [-11.5, 14, -16], [11.5, 32, 15], "coat"),
    ("belly", "body", [-8.5, 12.5, -12], [8.5, 14.5, 11], "under"),
    ("wool_l", "body", [-13.2, 16, -13], [-11, 29, 12], "coat"),
    ("wool_r", "body", [11, 16, -13], [13.2, 29, 12], "coat"),
    ("wool_top", "body", [-10, 31.5, -14], [10, 35, 13], "accent"),
    ("wool_front", "body", [-9.5, 16, -18.5], [9.5, 29, -15], "accent"),
    ("wool_back", "body", [-9.5, 17, 14], [9.5, 30, 17.5], "coat"),
    ("tuft_l", "body", [-13.5, 21, -6], [-12, 28, 5], "accent"),
    ("tuft_r", "body", [12, 20, -2], [13.5, 27, 9], "accent"),
    ("crown_wool", "body", [-6.5, 34.5, -8], [6.5, 36.5, 7], "coat"),
    ("neck", "head", [-6.5, 23, -21], [6.5, 33, -14], "coat"),
    ("head", "head", [-6, 24, -28], [6, 35, -19], "under"),
    ("cap_wool", "head", [-6.8, 33.5, -26.5], [6.8, 39.5, -18.5], "coat"),
    ("forelock", "head", [-4.5, 38.5, -25.5], [4.5, 41.2, -20.5], "accent"),
    ("muzzle", "head", [-3.8, 24.5, -31.5], [3.8, 29.5, -27.5], "under"),
    ("nose", "head", [-2, 26.8, -32.1], [2, 28.8, -31.2], "dark"),
    ("mouth", "head", [-2.2, 25, -31.8], [2.2, 25.8, -31.2], "dark"),
    ("eye_l", "head", [-5.6, 29.5, -28.4], [-3.1, 32, -27.8], "eye"),
    ("eye_r", "head", [3.1, 29.5, -28.4], [5.6, 32, -27.8], "eye"),
    ("ear_l", "head", [-11.5, 29.5, -23.5], [-6, 32.5, -20.5], "trim"),
    ("ear_l_tip", "head", [-12.2, 28.2, -23], [-9.8, 30, -20.8], "trim"),
    ("ear_r", "head", [6, 29.5, -23.5], [11.5, 32.5, -20.5], "trim"),
    ("ear_r_tip", "head", [9.8, 28.2, -23], [12.2, 30, -20.8], "trim"),
    ("tail", "tail", [-3.5, 22, 16], [3.5, 28, 21], "coat"),
    ("tail_tip", "tail", [-2.5, 21.5, 20.2], [2.5, 26.5, 23], "accent"),
])

_SHOCKER = _parts([
    ("leg_fl", "leg_fl", [-13, 0, -10], [-7, 15, -4], "dark"),
    ("leg_fr", "leg_fr", [7, 0, -10], [13, 15, -4], "dark"),
    ("leg_bl", "leg_bl", [-13, 0, 4], [-7, 15, 10], "dark"),
    ("leg_br", "leg_br", [7, 0, 4], [13, 15, 10], "dark"),
    ("body", "body", [-11, 12, -10], [11, 34, 10], "coat"),
    ("band_low", "body", [-12, 18, -9], [12, 22, 9], "accent"),
    ("band_high", "body", [-12, 27, -9], [12, 31, 9], "accent"),
    ("core_glow", "body", [-4, 17, -11], [4, 25, -10], "eye", True),
    ("head", "head", [-8, 33, -11], [8, 44, 6], "under"),
    ("brow", "head", [-9, 42, -12], [9, 46, 7], "coat"),
    ("eye_l", "head", [-5.5, 37, -11.6], [-2, 40, -11], "eye", True),
    ("eye_r", "head", [2, 37, -11.6], [5.5, 40, -11], "eye", True),
    ("coil_l", "head", [-7.5, 46, -3], [-5, 56, -0.5], "accent"),
    ("coil_r", "head", [5, 46, -3], [7.5, 56, -0.5], "accent"),
    ("coil_tip_l", "head", [-8.5, 56, -4], [-4, 60, 0.5], "eye", True),
    ("coil_tip_r", "head", [4, 56, -4], [8.5, 60, 0.5], "eye", True),
    ("tail", "tail", [-3, 16, 10], [3, 22, 17], "trim"),
])

_CRAWLER = _parts([
    ("belly", "body", [-14, 7, -14], [14, 15, 14], "under"),
    ("shell", "body", [-17, 12, -17], [17, 21, 17], "coat"),
    ("ridge", "body", [-13, 21, -13], [13, 27, 13], "trim"),
    ("cap", "body", [-8, 27, -8], [8, 31, 8], "accent"),
    ("head", "head", [-9, 9, -26], [9, 23, -12], "under"),
    ("eye_l", "head", [-7, 15, -27], [-4, 19, -26], "eye"),
    ("foot_f_l", "leg_fl", [-14, 0, -14], [-7, 12, -6], "under"),
    ("toe_f_l", "leg_fl", [-13, 0, -15], [-8, 3, -14], "dark"),
    ("foot_b_l", "leg_bl", [-14, 0, 6], [-7, 12, 14], "under"),
    ("toe_b_l", "leg_bl", [-13, 0, 5], [-8, 3, 6], "dark"),
    ("eye_r", "head", [4, 15, -27], [7, 19, -26], "eye"),
    ("foot_f_r", "leg_fr", [7, 0, -14], [14, 12, -6], "under"),
    ("toe_f_r", "leg_fr", [8, 0, -15], [13, 3, -14], "dark"),
    ("foot_b_r", "leg_br", [7, 0, 6], [14, 12, 14], "under"),
    ("toe_b_r", "leg_br", [8, 0, 5], [13, 3, 6], "dark"),
])

_GLIDER = _parts([
    ("body", "body", [-12, 6, -9], [12, 36, 10], "coat"),
    ("bib", "body", [-9, 8, -10], [9, 33, -9], "under"),
    ("head", "head", [-10, 34, -11], [10, 52, 8], "coat"),
    ("beak", "head", [-3, 37, -16], [3, 41, -11], "accent"),
    ("eye_l", "head", [-8, 41, -12], [-4, 46, -11], "eye"),
    ("foot_l", "leg_fl", [-10, 0, -10], [-2, 7, 3], "accent"),
    ("arm_l", "body", [-16, 19, -6], [-12, 32, 1], "dark"),
    ("rib0_l", "wing_l", [-18, 34, 2], [-9, 38, 7], "dark"),
    ("film0_l", "wing_l", [-18, 15, 3], [-9, 34, 6], "trim"),
    ("rib1_l", "wing_l", [-27, 40, 2], [-18, 44, 7], "dark"),
    ("film1_l", "wing_l", [-27, 22, 3], [-18, 40, 6], "trim"),
    ("rib2_l", "wing_l", [-36, 46, 2], [-27, 50, 7], "dark"),
    ("film2_l", "wing_l", [-36, 29, 3], [-27, 46, 6], "trim"),
    ("eye_r", "head", [4, 41, -12], [8, 46, -11], "eye"),
    ("foot_r", "leg_fr", [2, 0, -10], [10, 7, 3], "accent"),
    ("arm_r", "body", [12, 19, -6], [16, 32, 1], "dark"),
    ("rib0_r", "wing_r", [9, 34, 2], [18, 38, 7], "dark"),
    ("film0_r", "wing_r", [9, 15, 3], [18, 34, 6], "trim"),
    ("rib1_r", "wing_r", [18, 40, 2], [27, 44, 7], "dark"),
    ("film1_r", "wing_r", [18, 22, 3], [27, 40, 6], "trim"),
    ("rib2_r", "wing_r", [27, 46, 2], [36, 50, 7], "dark"),
    ("film2_r", "wing_r", [27, 29, 3], [36, 46, 6], "trim"),
])

_BLINKER = _parts([
    ("leg_l", "leg_fl", [-5, 0, -2], [-1.5, 26, 2], "coat"),
    ("leg_r", "leg_fr", [1.5, 0, -2], [5, 26, 2], "coat"),
    ("body", "body", [-6, 25, -3.5], [6, 46, 3.5], "coat"),
    ("chest", "body", [-3, 30, -4], [3, 42, -3.5], "under"),
    ("arm_l", "wing_l", [-10, 22, -2], [-7, 45, 2], "dark"),
    ("arm_r", "wing_r", [7, 22, -2], [10, 45, 2], "dark"),
    ("head", "head", [-7, 48, -6], [7, 62, 6], "coat"),
    ("crest", "head", [-8, 60, -7], [8, 65, 7], "dark"),
    ("eye", "head", [-3.5, 52, -6.8], [3.5, 57, -6], "eye", True),
    ("shard_1", "orbit", [-17, 38, -2], [-13, 44, 2], "eye", True),
    ("shard_2", "orbit", [13, 46, -2], [16, 51, 2], "eye", True),
    ("shard_3", "orbit", [-2, 30, 13], [2, 35, 16], "eye", True),
])


def _wild(record):
    lie, neck, tail, hip, front, back, wing_y, parts = build(record["shape"])
    bones = _bones(neck, tail, hip, front, back, wing_y)
    for part in parts:  # wings flap about their own inner edge, however wide the bird
        if part["parent"] in ("wing_l", "wing_r") and part["name"].startswith("wing"):
            x = part["to"][0] if part["parent"] == "wing_l" else part["from"][0]
            bones[part["parent"]] = {"parent": "body", "pivot": [x, part["to"][1], 0]}
    return {"lie_drop": lie, "swing": _swing(hip), "bones": bones,
            "tiles": tiles(record), "parts": parts}


def _swing(hip):
    """How much of the usual leg swing: legs past about half a block take
    shorter angles, or their feet cross and skate."""
    return round(max(0.4, min(1.0, 21 / hip)), 2)


def creature_models():
    """Returns the full `models/creatures.json` document."""
    wild = {record["key"]: _wild(record) for record in records()}
    return {
        "format": 1,
        "unit": 40,
        "models": {
            "hound": {"lie_drop": 11, "bones": _bones([27, -12], [26, 12], 18, -10, 10.5), "parts": _HOUND},
            "dairy": {"lie_drop": 17, "bones": _bones([39, -22], [41, 22], 23, -17, 15), "parts": _DAIRY},
            "mount": {"extends": "dairy", "parts": _SADDLE},
            "fowl": {"lie_drop": 6, "bones": _bones([17, -6], [15, 7], 8, 0, 0, 16), "parts": _FOWL},
            "fleece": {"lie_drop": 11.5, "bones": _bones([28, -16], [25, 16], 16, -9.75, 9.25), "parts": _FLEECE},
            "shocker": {"lie_drop": 11, "bones": _bones([34, -2], [19, 10], 15, -7, 7), "parts": _SHOCKER},
            "blinker": {"lie_drop": 22, "bones": _bones([47, 0], [30, 3], 26, 0, 0), "parts": _BLINKER},
            "crawler": {"lie_drop": 10, "bones": _bones([17, -12], [12, 14], 11, -10, 10), "parts": _CRAWLER},
            "glider": {"lie_drop": 16, "bones": _bones([35, -2], [12, 8], 10, 0, 0, 31), "parts": _GLIDER},
            **wild,
        },
    }


def write_creature_models(out):
    """Writes `models/creatures.json` and the animal names into pack `out`."""
    dest = Path(out) / "models" / "creatures.json"
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(json.dumps(creature_models(), indent=2) + "\n", encoding="utf-8")
    write_names(out)
