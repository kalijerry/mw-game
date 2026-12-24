"""Body plans that are not four legs under a level back: kangaroos, long-armed
apes and snails. Same frame and return shape as `pack_creature_plans`."""
from pack_creature_models_wild import _one, _pair


def _head(s, y, z):
    """Head with muzzle, nose, eyes and ears; its back face sits at depth `z`."""
    hw, hh, hl = s["head"]
    face = z - hl
    parts = _one("head", "head", hw, (y, y + hh), (face, z), "coat")
    mw = hw * 0.6
    parts += _one("muzzle", "head", mw, (y, y + hh * 0.45), (face - 2.5, face + 0.5), "under")
    parts += _one("nose", "head", mw * 0.45, (y + hh * 0.3, y + hh * 0.52), (face - 3, face - 2), "dark")
    size = max(1.4, hw * 0.35)
    parts += _pair("eye", "head", hw * 0.35, hw * 0.35 + size, (y + hh * 0.55, y + hh * 0.55 + size),
                   (face - 0.6, face), "eye")
    ear_h = s.get("ear_h", 3)
    parts += _pair("ear", "head", hw - 2, hw + 0.4, (y + hh - 0.5, y + hh + ear_h), (z - 3, z - 1), "coat")
    return parts, face


def _limbs(name, bone_l, bone_r, x, w, y, z, texture):
    out = []
    for side, bone, sx in (("l", bone_l, -1), ("r", bone_r, 1)):
        a, b = sx * x, sx * (x + w)
        out.append({"name": f"{name}_{side}", "parent": bone, "from": [min(a, b), y[0], z[0]],
                    "to": [max(a, b), y[1], z[1]], "texture": texture})
    return out


def upright(s):
    """Kangaroos: big hind feet, an upright body, small arms, a heavy tail."""
    leg = s["leg"]
    bw, bh, bl = s["body"]
    top = leg + bh
    parts = _limbs("shin", "leg_bl", "leg_br", bw - 3, 3.2, (1, leg + 2), (-1, 3), "coat")
    parts += _limbs("foot", "leg_bl", "leg_br", bw - 3, 3.2, (0, 2), (-7, 3), "dark")
    parts += _pair("haunch", "body", bw - 1, bw + 2, (leg - 3, leg + 7), (-2, bl + 1), "coat")
    parts += _one("body", "body", bw, (leg - 1, top), (-bl, bl), "coat")
    parts += _one("belly", "body", bw * 0.65, (leg, top - 2), (-bl - 0.4, -bl + 1), "under")
    parts += _limbs("arm", "leg_fl", "leg_fr", bw - 1, 2.2, (top - 11, top - 2), (-bl - 3, -bl), "coat")
    head, _ = _head(s, top - 2, 1)
    parts += head
    parts += _one("tail", "tail", 2.6, (leg - 4, leg), (bl - 1, bl + 9), "coat")
    parts += _one("tail_end", "tail", 2, (0, leg - 2), (bl + 7, bl + 11), "coat")
    return max(2, leg - 3), (top - 2, 0), (leg - 2, bl), leg, 0, 1, 44.0, parts


def ape(s):
    """Gibbons, orangutans and macaques: long arms to the ground, short legs."""
    leg = s["leg"]
    bw, bh, bl = s["body"]
    arm = s["arm"]
    w = s.get("limb_w", 3)
    top = leg + bh
    shoulder = top - 3
    parts = _limbs("leg", "leg_bl", "leg_br", bw - w, w, (1.5, leg), (bl - w, bl), "coat")
    parts += _limbs("foot", "leg_bl", "leg_br", bw - w, w, (0, 1.6), (bl - w - 2, bl), "dark")
    parts += _one("body", "body", bw, (leg - 1, top), (-bl, bl), "coat")
    parts += _one("chest", "body", bw * 0.65, (leg + 1, top - 3), (-bl - 0.4, -bl + 1), "under")
    front = -bl - 1
    parts += _limbs("arm", "leg_fl", "leg_fr", bw - 0.5, w, (shoulder - arm, shoulder + 2),
                    (front, front + w), "coat")
    parts += _limbs("hand", "leg_fl", "leg_fr", bw - 0.5, w, (max(0, shoulder - arm - 2), shoulder - arm),
                    (front - 1.5, front + w), "dark")
    head, _ = _head(s, top - 1, -1)
    parts += head
    return max(2, leg - 2), (top - 1, -2), (leg + 2, bl), leg, -bl, bl - w / 2, 44.0, parts


def snail(s):
    """A soft foot, two eye stalks and a coiled shell."""
    bw, bh, bl = s["body"]
    r = s["shell"]
    parts = _one("body", "body", bw, (0, bh), (-bl, bl), "coat")
    parts += _one("sole", "body", bw + 0.6, (0, 1.2), (-bl - 0.6, bl + 1.5), "under")
    parts += _one("head", "head", bw * 0.9, (bh - 1, bh + 3), (-bl - 1.5, -bl + 4), "coat")
    parts += _pair("stalk", "head", bw * 0.3, bw * 0.3 + 1.2, (bh + 2, bh + 8), (-bl, -bl + 1.2), "coat")
    parts += _pair("eye", "head", bw * 0.2, bw * 0.3 + 1.8, (bh + 7.6, bh + 10), (-bl - 0.6, -bl + 1.6), "eye")
    cz = bl * 0.25
    parts += _one("shell", "body", bw * 0.8, (bh - 0.5, bh + r * 2), (cz - r, cz + r), "trim")
    parts += _one("coil", "body", bw * 0.8 + 0.5, (bh + r * 0.45, bh + r * 1.55), (cz - r * 0.55, cz + r * 0.55), "accent")
    parts += _one("core", "body", bw * 0.8 + 0.9, (bh + r * 0.8, bh + r * 1.2), (cz - r * 0.2, cz + r * 0.2), "dark")
    return 0, (bh + 1, -bl), (bh, bl), bh, -bl * 0.5, bl * 0.5, 44.0, parts


MORE_PLANS = {"upright": upright, "ape": ape, "snail": snail}
