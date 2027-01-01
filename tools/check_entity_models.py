"""Validation of models/creatures.json and models/players.json for check_pack."""
import json
import math
from pathlib import Path

CREATURE_SPECIES = {
    "hound": "hound",
    "dairy": "dairy",
    "mount": "dairy",
    "fowl": "fowl",
    "fleece": "fleece",
    "shocker": "shocker",
    "crawler": "crawler",
    "glider": "glider",
    "blinker": "blinker",
    "wanderer": "wanderer",
    "archer": "archer",
    "wandering_trader": "wandering_trader",
    "pack_beast": "pack_beast",
}
CREATURE_BONES = {"body", "head", "tail", "leg_fl", "leg_fr", "leg_bl", "leg_br", "wing_l", "wing_r", "orbit"}
CREATURE_SLOT_ORDER = ("coat", "under", "trim", "dark", "accent", "eye")
CREATURE_SLOTS = set(CREATURE_SLOT_ORDER)

PLAYER_STYLES = {"smith", "ranger", "suit"}
PLAYER_BONES = {
    "hips", "torso", "head", "arm_l", "arm_r", "fore_l", "fore_r",
    "thigh_l", "thigh_r", "shin_l", "shin_r",
}
PLAYER_SLOTS = {
    "face", "skin", "hair", "coat", "coat_front", "coat_back",
    "sleeve", "pants", "boot", "glove", "accent", "metal", "pack", "lens",
}

FACE_ALIASES = {
    "all", "right", "east", "pos_x", "left", "west", "neg_x",
    "top", "up", "pos_y", "bottom", "down", "neg_y",
    "back", "south", "pos_z", "front", "north", "neg_z",
}
FACE_CANON = {
    "right": 0, "east": 0, "pos_x": 0,
    "left": 1, "west": 1, "neg_x": 1,
    "top": 2, "up": 2, "pos_y": 2,
    "bottom": 3, "down": 3, "neg_y": 3,
    "back": 4, "south": 4, "pos_z": 4,
    "front": 5, "north": 5, "neg_z": 5,
}


def _is_num(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)


def _check_vec3(v, label, errors):
    if not isinstance(v, list) or len(v) != 3 or not all(_is_num(x) for x in v):
        errors.append(f"{label} must be 3 finite numbers")
        return False
    return True


def _check_bones(bones, allowed, label, errors):
    if not isinstance(bones, dict):
        errors.append(f"{label}.bones must be an object")
        return
    parents = {}
    for name, spec in bones.items():
        if name not in allowed:
            errors.append(f"{label}.bones: unknown bone '{name}'")
            continue
        if not isinstance(spec, dict):
            errors.append(f"{label}.bones.{name}: must be an object")
            continue
        if "parent" in spec:
            parent = spec["parent"]
            if parent is not None and parent not in allowed:
                errors.append(f"{label}.bones.{name}: unknown parent '{parent}'")
            else:
                parents[name] = parent
        if "pivot" in spec:
            _check_vec3(spec["pivot"], f"{label}.bones.{name}.pivot", errors)
    for name in parents:
        seen, cur = set(), name
        while cur is not None:
            if cur in seen:
                errors.append(f"{label}.bones: cycle involving '{cur}'")
                break
            seen.add(cur)
            cur = parents.get(cur)


def _check_part(part, bones, slots, tex_name, pack, check_tex, label, errors):
    if not isinstance(part, dict):
        errors.append(f"{label}: part must be an object")
        return
    name = part.get("name")
    if not isinstance(name, str) or not name:
        errors.append(f"{label}: missing part name")
    parent = part.get("parent")
    if parent not in bones:
        errors.append(f"{label} ({name}): unknown parent bone '{parent}'")
    lo_ok = _check_vec3(part.get("from"), f"{label} ({name}).from", errors)
    hi_ok = _check_vec3(part.get("to"), f"{label} ({name}).to", errors)
    if lo_ok and hi_ok and any(not (a < b) for a, b in zip(part["from"], part["to"])):
        errors.append(f"{label} ({name}): box must satisfy from < to on every axis")
    if "pivot" in part:
        _check_vec3(part["pivot"], f"{label} ({name}).pivot", errors)
    if "glow" in part and not isinstance(part["glow"], bool):
        errors.append(f"{label} ({name}): glow must be a boolean")
    if "uv" in part:
        uv = part["uv"]
        ok = isinstance(uv, list) and len(uv) == 4 and all(_is_num(x) and 0 <= x <= 1 for x in uv)
        if not ok or not (uv[0] < uv[2] and uv[1] < uv[3]):
            errors.append(f"{label} ({name}): uv must be [u0,v0,u1,v1] in 0..1 with u0<u1, v0<v1")
    covered, used = [False] * 6, set()
    if "texture" in part:
        tex = part["texture"]
        if tex not in slots:
            errors.append(f"{label} ({name}): unknown texture slot '{tex}'")
        else:
            covered = [True] * 6
            used.add(tex)
    if "faces" in part:
        faces = part["faces"]
        if not isinstance(faces, dict):
            errors.append(f"{label} ({name}): faces must be an object")
        else:
            if "all" in faces:
                tex = faces["all"]
                if tex not in slots:
                    errors.append(f"{label} ({name}): unknown faces.all slot '{tex}'")
                else:
                    covered = [True] * 6
                    used.add(tex)
            for fname, tex in faces.items():
                if fname == "all":
                    continue
                if fname not in FACE_ALIASES:
                    errors.append(f"{label} ({name}): unknown face '{fname}'")
                    continue
                if tex not in slots:
                    errors.append(f"{label} ({name}): unknown faces.{fname} slot '{tex}'")
                    continue
                covered[FACE_CANON[fname]] = True
                used.add(tex)
    if not all(covered):
        errors.append(f"{label} ({name}): not all 6 faces have a texture slot")
    if check_tex:
        for slot in sorted(used):
            tile = tex_name(slot)
            if not (pack / "textures" / "item" / f"{tile}.png").is_file():
                errors.append(f"{label} ({name}): missing texture item/{tile}")


def _check_table(pack, rel, known, bones, slots, prefix, errors):
    path = Path(pack) / "models" / rel
    if not path.is_file():
        return
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        errors.append(f"{rel}: {exc}")
        return
    if not isinstance(data, dict):
        errors.append(f"{rel}: root must be an object")
        return
    if data.get("format") != 1:
        errors.append(f"{rel}: format must be 1")
    if not _is_num(data.get("unit")) or abs(data["unit"] - 40) > 1e-4:
        errors.append(f"{rel}: unit must be 40")
    models = data.get("models")
    if not isinstance(models, dict) or not models:
        errors.append(f"{rel}: models must be a non-empty object")
        return
    check_tex = (Path(pack) / "textures" / "item").is_dir()
    for key, spec in models.items():
        # A model that names its own six tiles is a wild animal from the data table.
        own = spec.get("tiles") if isinstance(spec, dict) else None
        if key not in known and own is None:
            errors.append(f"{rel}: unknown model '{key}'")
            continue
        if not isinstance(spec, dict):
            errors.append(f"{rel}.{key}: must be an object")
            continue
        if "extends" in spec:
            base, seen, cur = spec["extends"], {key}, spec["extends"]
            if base not in models:
                errors.append(f"{rel}.{key}: extends missing model '{base}'")
            while isinstance(cur, str) and cur in models:
                if cur in seen:
                    errors.append(f"{rel}.{key}: extends cycle involving '{cur}'")
                    break
                seen.add(cur)
                nxt = models.get(cur)
                cur = nxt.get("extends") if isinstance(nxt, dict) else None
        if "lie_drop" in spec and (not _is_num(spec["lie_drop"]) or spec["lie_drop"] < 0):
            errors.append(f"{rel}.{key}: lie_drop must be a non-negative number")
        if "bones" in spec:
            _check_bones(spec["bones"], bones, f"{rel}.{key}", errors)
        parts = spec.get("parts")
        if not isinstance(parts, list) or (not parts and "extends" not in spec):
            errors.append(f"{rel}.{key}: parts must be a non-empty list")
            continue
        if own is None:
            tex_name = lambda slot, stem=prefix(key): f"{stem}{slot}"
        elif isinstance(own, list) and len(own) == len(CREATURE_SLOT_ORDER) and all(isinstance(t, str) for t in own):
            tex_name = lambda slot, own=own: own[CREATURE_SLOT_ORDER.index(slot)].removeprefix("base:")
        else:
            errors.append(f"{rel}.{key}: tiles must be six texture keys")
            continue
        for idx, part in enumerate(parts):
            _check_part(part, bones, slots, tex_name, Path(pack), check_tex, f"{rel}.{key}.parts[{idx}]", errors)


def check_entity_models(pack, errors):
    """Validates optional `models/creatures.json` and `models/players.json`."""
    _check_table(
        pack, "creatures.json", set(CREATURE_SPECIES), CREATURE_BONES, CREATURE_SLOTS,
        lambda k: f"creature_{CREATURE_SPECIES[k]}_", errors,
    )
    _check_table(
        pack, "players.json", PLAYER_STYLES, PLAYER_BONES, PLAYER_SLOTS,
        lambda k: f"player_{k}_", errors,
    )
