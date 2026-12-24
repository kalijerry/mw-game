"""Body plans for wild animals. A data record picks a plan and gives a few
sizes in 1/40-block units; the plan lays out the boxes. Same frame as
`pack_creature_models`: feet at origin, +X right, front faces -Z."""
from pack_creature_extras import markings
from pack_creature_models_wild import WILD, _legs, _one, _pair
from pack_creature_plans_more import MORE_PLANS


def _face(w, y, z):
    """Two eyes with a glint on a head front at depth `z`, centred at height `y`."""
    x0, x1 = w * 0.35, w * 0.8
    size = max(1.6, w * 0.45)
    return (_pair("eye", "head", x0, x1, (y, y + size), (z - 0.6, z), "eye")
            + _pair("glint", "head", x1 - 1.2, x1 - 0.2, (y + size - 1.2, y + size - 0.2),
                    (z - 0.8, z - 0.4), "under"))


def _ears(kind, w, top, z, color="coat"):
    if kind == "none":
        return []
    wide, tall = {"round": (0.45, 0.4), "pointed": (0.35, 0.7), "long": (0.3, 1.9), "flap": (0.5, 0.8)}[kind]
    ew, eh = max(1.5, w * wide), max(2.0, w * tall)
    if kind == "flap":  # hangs outwards from the head, elephant style
        return _pair("ear", "head", w, w + ew * 2, (top - eh * 1.5, top), (z, z + 2), color)
    out = _pair("ear", "head", w - ew, w, (top, top + eh), (z, z + 2.4), color)
    return out + _pair("ear_in", "head", w - ew + 0.6, w - 0.6, (top + 0.8, top + eh - 0.8),
                       (z - 0.4, z + 0.1), "accent")


def _horns(kind, w, top, z, muzzle_end, muzzle_y, mw):
    if kind == "none":
        return []
    if kind == "horns":
        return (_pair("horn", "head", w - 1, w + 3, (top - 2, top), (z + 2, z + 4), "trim")
                + _pair("horn_tip", "head", w + 1.5, w + 3, (top, top + 4), (z + 2, z + 4), "trim"))
    if kind == "antlers":
        return (_pair("antler_stem", "head", w - 2.5, w - 0.5, (top - 0.5, top + 9), (z + 3, z + 5), "trim")
                + _pair("antler_beam", "head", w - 0.5, w + 4, (top + 6, top + 8), (z + 3, z + 5), "trim")
                + _pair("antler_tip", "head", w + 2.5, w + 4.5, (top + 8, top + 15), (z + 3, z + 5), "trim"))
    if kind == "nose":  # one or two horns on the muzzle
        return (_one("horn", "head", 1.6, (muzzle_y, muzzle_y + 7), (muzzle_end + 0.5, muzzle_end + 3), "trim")
                + _one("horn_back", "head", 1.1, (muzzle_y, muzzle_y + 4), (muzzle_end + 4.5, muzzle_end + 6.5), "trim"))
    if kind == "tusks":
        # Beside the muzzle and below it, so they are not buried in it.
        return _pair("tusk", "head", mw - 0.4, mw + 1.6, (muzzle_y - 14, muzzle_y - 5),
                     (muzzle_end - 1.5, muzzle_end + 0.5), "trim")
    raise ValueError(f"unknown horns {kind}")


def _tail(kind, y, z):
    if kind == "none":
        return []
    if kind == "short":
        return _one("tail", "tail", 2.2, (y - 3, y + 2), (z - 0.5, z + 4), "under")
    if kind == "long":
        return (_one("tail", "tail", 1.3, (y - 2, y + 0.6), (z - 0.5, z + 13), "coat")
                + _one("tuft", "tail", 1.8, (y - 2.5, y + 1.1), (z + 12, z + 17), "dark"))
    if kind == "bushy":
        return (_one("tail", "tail", 3, (y - 5, y + 1), (z - 0.5, z + 12), "coat")
                + _one("tail_tip", "tail", 2.4, (y - 4.4, y + 0.4), (z + 11.5, z + 16), "under"))
    if kind == "ringed":
        out = []
        for k in range(5):
            out += _one(f"ring_{k}", "tail", 2.6 - k % 2 * 0.2, (y - 3, y + 1),
                        (z - 0.5 + k * 3, z + 2.5 + k * 3), "dark" if k % 2 else "coat")
        return out
    if kind == "flat":  # a beaver's paddle
        return (_one("tail", "tail", 1.5, (y - 6, y - 3), (z - 0.5, z + 4), "coat")
                + _one("paddle", "tail", 4.5, (y - 6.4, y - 4.4), (z + 3.5, z + 14), "dark"))
    raise ValueError(f"unknown tail {kind}")


def quadruped(s):
    """Mammals, tortoises, lizards: four legs, a body, a head on a neck."""
    leg, leg_w = s["leg"], s["leg_w"]
    bw, bh, bl = s["body"]
    rise, reach = s["neck"]
    hw, hh, hl = s["head"]
    mw, mh, ml = s["muzzle"]
    extras = s.get("extras", [])
    body_top = leg - 1 + bh
    front, back = -bl + leg_w / 2 + 1, bl - leg_w / 2 - 1
    hoof = min(3, leg / 3)
    parts = _legs(bw - leg_w, bw - 0.2, (front - leg_w / 2, front + leg_w / 2),
                  (back - leg_w / 2, back + leg_w / 2),
                  [(hoof, leg, 0, "dark" if "socks" in extras else "coat"), (0, hoof, 0.3, "dark")])
    parts += _one("body", "body", bw, (leg - 1, body_top), (-bl, bl), "coat")
    if "belly" in extras:
        parts += _one("belly", "body", bw * 0.8, (leg - 2.4, leg - 0.9), (-bl * 0.7, bl * 0.7), "under")
    head_y = body_top - hh / 2 + rise
    head_z = -bl - reach  # rear face of the head
    if rise > 2 or reach > 2:
        parts += _one("neck", "head", hw * 0.7, (body_top - bh * 0.45, head_y + 2),
                      (head_z - 2, -bl + 3), "coat")
    face_z = head_z - hl
    parts += _one("head", "head", hw, (head_y, head_y + hh), (face_z, head_z + 1), "coat")
    end = face_z - ml
    trunk = "trunk" in extras
    parts += _one("muzzle", "head", mw, (head_y, head_y + mh), (end, face_z + 0.5), "coat" if trunk else "under")
    if trunk:
        parts += _one("trunk", "head", mw * 0.6, (max(2, head_y - hh * 0.9), head_y + mh + 1),
                      (end - 4, end + 1), "coat")
    else:
        parts += _one("nose", "head", mw * 0.6, (head_y + mh - 2.4, head_y + mh + 0.4), (end - 0.8, end + 0.6), "dark")
    parts += _face(hw, head_y + max(mh, hh * 0.45), face_z)
    parts += _ears(s.get("ears", "round"), hw, head_y + hh, head_z - 2.5,
                   "dark" if "dark_ears" in extras else "coat")
    parts += _horns(s.get("horns", "none"), hw, head_y + hh, face_z, end, head_y + mh, mw)
    parts += _tail(s.get("tail", "short"), body_top - 2, bl)
    if "mane" in extras:
        parts += _one("mane", "head", hw * 0.35, (head_y - 1, head_y + hh + 2.5), (head_z + 0.8, head_z + 4), "dark")
        parts += _one("mane_back", "body", 2, (body_top - 0.4, body_top + 2.5), (-bl, -bl * 0.2), "dark")
    if "hump" in extras:
        parts += _one("hump", "body", bw * 0.7, (body_top - 0.5, body_top + bh * 0.4), (-bl * 0.6, bl * 0.1), "coat")
    if "stripes" in extras:
        for k, at in enumerate((-0.6, -0.1, 0.4)):
            parts += _one(f"stripe_{k}", "body", bw + 0.25, (leg + bh * 0.3, body_top + 0.25),
                          (bl * at, bl * at + 2.2), "dark")
    if "spots" in extras:
        for k, (y, z) in enumerate(((0.55, -0.55), (0.25, 0.05), (0.6, 0.55))):
            tall, long = max(3, bh * 0.22), max(1.5, bl * 0.14)
            parts += _pair(f"spot_{k}", "body", bw - 0.2, bw + 0.3, (leg + bh * y, leg + bh * y + tall),
                           (bl * z - long, bl * z + long), "accent")
    if "shell" in extras:
        parts += _one("shell", "body", bw + 1.5, (leg + bh * 0.35, body_top + 3), (-bl * 0.95, bl * 0.95), "trim")
        parts += _one("shell_top", "body", bw * 0.6, (body_top + 3, body_top + 6), (-bl * 0.6, bl * 0.6), "dark")
    parts += markings(extras, {"bw": bw, "bl": bl, "top": body_top, "leg": leg, "hw": hw, "hh": hh,
                               "head_y": head_y, "face_z": face_z, "head_z": head_z})
    lie = max(2, leg - 4)
    # With a neck, head and neck turn about its foot, or the neck would leave the body.
    necked = rise > 2 or reach > 2
    pivot = (body_top - bh * 0.3, -bl + 1) if necked else (head_y + hh * 0.3, head_z)
    return lie, pivot, (body_top - 2, bl), leg, front, back, 44.0, parts


def bird(s):
    """Walking birds: two legs, folded wings that flap when running."""
    leg = s["leg"]
    bw, bh, bl = s["body"]
    neck = s["neck"]
    hw, hh, hl = s["head"]
    beak_h, beak_l = s["beak"]
    top = leg - 1 + bh
    parts = []
    for side, bone, sx in (("l", "leg_fl", -1), ("r", "leg_fr", 1)):
        x = sx * bw * 0.45
        for name, y, z, grow in (("leg", (1, leg), (-0.9, 0.9), 0), ("foot", (0, 1.4), (-3, 1.4), 1)):
            parts.append({"name": f"{name}_{side}", "parent": bone, "from": [x - 0.9 - grow, y[0], z[0]],
                          "to": [x + 0.9 + grow, y[1], z[1]], "texture": "accent"})
    parts += _one("body", "body", bw, (leg - 1, top), (-bl, bl), "coat")
    parts += _one("belly", "body", bw * 0.8, (leg - 2, leg - 0.8), (-bl * 0.7, bl * 0.7), "under")
    head_y = top - 2 + neck
    head_z = -bl + 2
    if neck > 2:
        parts += _one("neck", "head", max(1.2, hw * 0.55), (top - 3, head_y + 1), (head_z - 3, head_z), "coat")
    face_z = head_z - hl
    parts += _one("head", "head", hw, (head_y, head_y + hh), (face_z, head_z), "coat")
    parts += _one("beak", "head", max(0.8, hw * 0.4), (head_y + 1, head_y + 1 + beak_h),
                  (face_z - beak_l, face_z + 0.4), "trim")
    parts += _face(hw, head_y + hh * 0.45, face_z)
    for side, bone, sx in (("l", "wing_l", -1), ("r", "wing_r", 1)):
        a, b = sx * bw, sx * (bw + 1.6)
        parts.append({"name": f"wing_{side}", "parent": bone, "from": [min(a, b), leg + 1, -bl * 0.6],
                      "to": [max(a, b), top - 1, bl * 0.8], "texture": s.get("wing", "under")})
    if "chest" in s:
        parts += _one("chest", "body", bw * 0.75, (leg, top - 2), (-bl - 0.4, -bl + 0.6), s["chest"])
    tail = s.get("tail", "short")
    if tail == "short":
        parts += _one("tail", "tail", bw * 0.6, (top - 5, top + 1), (bl - 0.5, bl + 4), "coat")
    elif tail == "fan":
        parts += _one("tail", "tail", bw * 1.8, (top - 4, top + neck + 6), (bl - 0.2, bl + 1.6), "accent")
        parts += _one("tail_eyes", "tail", bw * 1.4, (top + neck, top + neck + 3), (bl + 1.4, bl + 1.9), "dark")
    elif tail == "long":
        parts += _one("tail", "tail", bw * 0.45, (top - 4, top - 1), (bl - 0.5, bl + 16), "dark")
    else:
        raise ValueError(f"unknown tail {tail}")
    if "crest" in s.get("extras", []):
        parts += _one("crest", "head", 0.8, (head_y + hh, head_y + hh + 4), (face_z + 1, head_z - 1), "accent")
    lie = max(2, leg - 2)
    wing_y = top - 2
    pivot = (top - 2, -bl + 1.5) if neck > 2 else (head_y + hh * 0.3, head_z - 2)
    return lie, pivot, (top - 3, bl), leg, 0, 0, wing_y, parts


def frog(s):
    """Frogs and toads: wide mouth, eyes on top, folded hind legs."""
    bw, bh, bl = s["body"]
    leg = s["leg"]
    top = leg + bh
    parts = _legs(bw - 1, bw + 2, (-bl + 1, -bl + 4), (bl - 6, bl), [(0, leg + 1, 0, "coat")])
    parts += _pair("haunch", "body", bw - 1, bw + 2.5, (1, leg + bh * 0.6), (bl * 0.2, bl), "coat")
    parts += _one("body", "body", bw, (leg - 0.5, top), (-bl, bl), "coat")
    parts += _one("belly", "body", bw * 0.8, (leg - 2, leg), (-bl * 0.8, bl * 0.6), "under")
    parts += _one("head", "head", bw * 0.95, (leg, top + 1), (-bl - 6, -bl + 1), "coat")
    parts += _one("mouth", "head", bw, (leg + bh * 0.35, leg + bh * 0.35 + 1), (-bl - 6.4, -bl - 4), "dark")
    parts += _pair("bulge", "head", bw * 0.35, bw * 0.95, (top + 1, top + 5), (-bl - 5, -bl - 0.5), "coat")
    parts += _pair("eye", "head", bw * 0.45, bw * 0.85, (top + 1.8, top + 4.2), (-bl - 5.6, -bl - 5), "eye")
    parts += _pair("glint", "head", bw * 0.65, bw * 0.8, (top + 3.2, top + 4), (-bl - 5.8, -bl - 5.4), "under")
    # A frog's head is most of its front; turning it about the middle keeps it on.
    return max(1, leg - 2), (top - 2, -bl - 2), (leg + 2, bl), leg, -bl + 2.5, bl - 3, 44.0, parts


def crab(s):
    """Crabs and lobsters: a flat shell, two claws, short side legs."""
    bw, bh, bl = s["body"]
    leg = s["leg"]
    claw = s["claw"]
    top = leg + bh
    # Claws and eye stalks ride the shell: turned like a head they swung through it.
    parts = _legs(bw - 1, bw + 4, (-bl * 0.4 - 1, -bl * 0.4 + 1), (bl * 0.5 - 1, bl * 0.5 + 1),
                  [(leg - 1, leg + 1.5, 0, "coat"), (0, leg - 1, -0.8, "dark")])
    parts += _one("shell", "body", bw, (leg, top), (-bl, bl), "coat")
    parts += _one("shell_top", "body", bw * 0.7, (top, top + 2), (-bl * 0.6, bl * 0.7), "accent")
    parts += _one("belly", "body", bw * 0.75, (leg - 1.2, leg), (-bl * 0.8, bl * 0.8), "under")
    parts += _pair("arm", "body", bw * 0.6, bw * 0.6 + 2.5, (leg, leg + 2.5), (-bl - 4, -bl + 1), "coat")
    parts += _pair("claw", "body", bw * 0.5, bw * 0.5 + claw, (leg - 1, leg + claw * 0.8), (-bl - 4 - claw, -bl - 3.5), "trim")
    parts += _pair("stalk", "body", 2, 3.2, (top - 1, top + 3), (-bl, -bl + 1.2), "coat")
    parts += _pair("eye", "body", 1.6, 3.6, (top + 2.6, top + 4.8), (-bl - 0.6, -bl + 1.4), "eye")
    if "fan" in s.get("extras", []):  # a lobster's tail
        parts += _one("tail", "tail", bw * 0.6, (leg, top - 1), (bl - 0.5, bl + 9), "coat")
        parts += _one("tail_fan", "tail", bw, (leg, leg + 1.6), (bl + 8.5, bl + 13), "trim")
    return max(1, leg - 1), (top - 1, -bl), (top - 2, bl), leg, -bl * 0.4, bl * 0.5, 44.0, parts


PLANS = {"quadruped": quadruped, "bird": bird, "frog": frog, "crab": crab, **MORE_PLANS}


def build(shape):
    """`(lie, neck, tail, hip, front_z, back_z, wing_y, parts)` for one record."""
    if shape["plan"] == "custom":
        lie, neck, tail, hip, front, back, parts = WILD[shape["name"]]
        return lie, neck, tail, hip, front, back, 44.0, parts
    return PLANS[shape["plan"]](shape)
