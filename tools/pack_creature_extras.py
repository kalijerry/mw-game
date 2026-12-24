"""Markings that a `quadruped` record can ask for by name in `extras`, on top of
the ones the plan itself lays out. `g` holds the plan's measurements."""
from pack_creature_models_wild import _one, _pair


def markings(extras, g):
    bw, bl, top, leg = g["bw"], g["bl"], g["top"], g["leg"]
    hw, hh, head_y, face_z, head_z = g["hw"], g["hh"], g["head_y"], g["face_z"], g["head_z"]
    parts = []
    if "ruff" in extras:  # a male lion's mane: behind the face, around head and chin
        parts += _one("ruff", "head", hw + 2.5, (head_y - 3.5, head_y + hh + 3), (head_z - 3, head_z + 3), "dark")
    if "eyepatch" in extras:
        parts += _pair("patch", "head", hw * 0.2, hw * 0.95, (head_y + hh * 0.3, head_y + hh * 0.8),
                       (face_z - 0.35, face_z), "dark")
    if "mask" in extras:  # a band right across the eyes
        parts += _one("mask", "head", hw + 0.2, (head_y + hh * 0.38, head_y + hh * 0.72),
                      (face_z - 0.35, face_z + 2.5), "dark")
    if "face_stripe" in extras:
        parts += _one("face_stripe", "head", hw * 0.18, (head_y + hh * 0.3, head_y + hh + 0.3),
                      (face_z - 0.45, head_z - 1), "accent")
    if "shoulders" in extras:
        parts += _one("shoulder_band", "body", bw + 0.3, (leg - 1.3, top + 0.3), (-bl * 0.75, -bl * 0.25), "dark")
    if "back_stripe" in extras:
        parts += _one("back_stripe", "body", bw * 0.28, (top - 0.3, top + 0.6), (-bl - 0.3, bl + 0.3), "accent")
    if "quills" in extras:  # rows of spines, alternating so they read as prickly
        for row in range(4):
            z = -bl * 0.6 + row * bl * 0.45
            x = bw * (0.15 if row % 2 else 0.4)
            tex = "dark" if row % 2 else "trim"
            parts += _pair(f"quill_{row}", "body", x, x + 1.2, (top - 0.5, top + 4), (z, z + 1.4), tex)
            parts += _pair(f"quill_side_{row}", "body", bw - 1.2, bw + 0.8, (top - 2, top + 2), (z + 1, z + 2.4), tex)
    return parts
