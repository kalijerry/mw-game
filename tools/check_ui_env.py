"""Validates gui.json tokens/assets/icons/variants, vector fonts, and environment.json."""
import json
import re
import struct
from pathlib import Path

HEX6 = re.compile(r"^#[0-9a-fA-F]{6}$")
HEX6_OR_8 = re.compile(r"^#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$")
SFNT_MAGICS = (b"\x00\x01\x00\x00", b"OTTO", b"true", b"typ1", b"ttcf")
PNG_SIG = b"\x89PNG\r\n\x1a\n"
PNG_MODES = {0: "L", 2: "RGB", 3: "P", 4: "LA", 6: "RGBA"}
GUI_VARIANTS = {"dark", "light", "classic", "glass"}


def _is_num(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def _is_nonneg_int(value):
    return isinstance(value, int) and not isinstance(value, bool) and value >= 0


def _gui_tex_info(pack, name):
    if not isinstance(name, str) or not name or name.startswith("/") or ".." in Path(name).parts:
        return None
    path = Path(pack) / "textures" / "gui" / (name + ".png")
    if not path.is_file():
        return None
    try:
        with path.open("rb") as fh:
            head = fh.read(29)
    except OSError:
        return None
    if len(head) < 26 or head[:8] != PNG_SIG or head[12:16] != b"IHDR":
        return None
    width, height, _depth, color_type = struct.unpack(">IIBB", head[16:26])
    if width <= 0 or height <= 0:
        return None
    return (width, height), PNG_MODES.get(color_type, f"type-{color_type}")


def _check_slice(label, cut, size, errors):
    w, h = size
    if not isinstance(cut, list) or len(cut) != 4 or not all(_is_nonneg_int(c) for c in cut):
        errors.append(f"{label} slice {cut!r} must be 4 non-negative ints")
        return
    top, right, bottom, left = cut
    if top + bottom >= h or left + right >= w:
        errors.append(f"{label} slice {cut} does not fit {size}")


def _check_elements_map(pack, prefix, elems, errors):
    if not isinstance(elems, dict):
        errors.append(f"{prefix}: elements must be an object")
        return
    for name, el in elems.items():
        if not isinstance(el, dict):
            errors.append(f"{prefix}: {name} must be an object")
            continue
        tex = el.get("texture", "")
        info = _gui_tex_info(pack, tex)
        if info is None:
            errors.append(f"{prefix}: {name} has no texture gui/{tex}")
            continue
        size, mode = info
        if mode not in ("RGBA", "P"):
            errors.append(f"{prefix}: gui/{tex}.png must be RGBA or P (got {mode})")
        cut = el.get("slice")
        if cut is not None:
            _check_slice(f"{prefix}: {name}", cut, size, errors)


def _check_icons_map(pack, prefix, icons, errors):
    if not isinstance(icons, dict):
        errors.append(f"{prefix}: icons must be an object")
        return
    for name, spec in icons.items():
        if isinstance(spec, str):
            tex = spec
        elif isinstance(spec, dict):
            tex = spec.get("texture", "")
            if "tint" in spec and not isinstance(spec["tint"], bool):
                errors.append(f"{prefix}: {name}.tint must be true or false")
        else:
            errors.append(f"{prefix}: {name} must be a texture string or object")
            continue
        info = _gui_tex_info(pack, tex)
        if info is None:
            errors.append(f"{prefix}: {name} has no texture gui/{tex}")
            continue
        _size, mode = info
        if mode not in ("RGBA", "P"):
            errors.append(f"{prefix}: gui/{tex}.png must be RGBA or P (got {mode})")


def check_gui_assets(pack, data, errors):
    """Validates gui.json elements, 9-slices (top+bottom<h, left+right<w), icons, and variants."""
    if not isinstance(data, dict):
        return
    if "elements" in data:
        _check_elements_map(pack, "gui.json", data["elements"], errors)
    if "icons" in data:
        _check_icons_map(pack, "gui.json.icons", data["icons"], errors)
    if "variants" in data:
        variants = data["variants"]
        if not isinstance(variants, dict):
            errors.append("gui.json: variants must be an object")
            return
        for vname, vobj in variants.items():
            if vname not in GUI_VARIANTS:
                errors.append(f"gui.json: unknown variant '{vname}'")
                continue
            if not isinstance(vobj, dict):
                errors.append(f"gui.json: variants.{vname} must be an object")
                continue
            if "elements" in vobj:
                _check_elements_map(pack, f"gui.json.variants.{vname}", vobj["elements"], errors)
            if "icons" in vobj:
                _check_icons_map(pack, f"gui.json.variants.{vname}.icons", vobj["icons"], errors)


def check_gui_tokens(data, errors):
    """Validates optional scale, pad, border, and colors fields in gui.json."""
    if not isinstance(data, dict):
        return
    if "scale" in data and (not _is_num(data["scale"]) or data["scale"] <= 0):
        errors.append("gui.json: scale must be a positive number")
    for key in ("pad", "border"):
        if key in data and (not _is_num(data[key]) or data[key] < 0):
            errors.append(f"gui.json: {key} must be a non-negative number")
    colors = data.get("colors")
    if colors is not None:
        if not isinstance(colors, dict):
            errors.append("gui.json: colors must be an object")
        else:
            for name, val in colors.items():
                if not isinstance(val, str) or not HEX6_OR_8.match(val):
                    errors.append(f"gui.json: colors.{name} bad color {val!r}")


def check_vector_fonts(pack, errors):
    """Checks optional .ttf/.otf font files in <pack>/font/ for non-empty sfnt headers."""
    font_dir = Path(pack) / "font"
    if not font_dir.is_dir():
        return
    for path in sorted(font_dir.iterdir()):
        if not path.is_file() or path.suffix.lower() not in (".ttf", ".otf"):
            continue
        try:
            head = path.read_bytes()[:4]
        except OSError as exc:
            errors.append(f"font/{path.name}: {exc}")
            continue
        if len(head) < 4 or head not in SFNT_MAGICS:
            errors.append(f"font/{path.name}: invalid TTF/OTF header")


def check_environment(pack, errors):
    """Validates optional <pack>/environment.json colors and numeric ranges."""
    path = Path(pack) / "environment.json"
    if not path.is_file():
        return
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        errors.append(f"environment.json: {exc}")
        return
    if not isinstance(data, dict):
        errors.append("environment.json: root must be an object")
        return

    def hex_field(value, label):
        if value is not None and (not isinstance(value, str) or not HEX6.match(value)):
            errors.append(f"environment.json: bad color {label}={value!r}")

    for key in ("sun_color", "moon_color", "block_light_color", "shadow_tint", "water_color"):
        if key in data:
            hex_field(data[key], key)
    sky = data.get("sky")
    if isinstance(sky, dict):
        for key in ("day", "dusk", "night"):
            if key in sky:
                hex_field(sky[key], f"sky.{key}")
    ambient = data.get("ambient")
    if isinstance(ambient, dict):
        for key in ("day", "night"):
            if key in ambient:
                hex_field(ambient[key], f"ambient.{key}")
    ao = data.get("ambient_occlusion")
    if ao is not None and (not _is_num(ao) or not 0 <= ao <= 1):
        errors.append("environment.json: ambient_occlusion must be in 0..1")
    fog = data.get("fog")
    if isinstance(fog, dict):
        if "color" in fog:
            hex_field(fog["color"], "fog.color")
        start, end = fog.get("start"), fog.get("end")
        if start is not None and (not _is_num(start) or not 0 <= start <= 1):
            errors.append("environment.json: fog.start must be in 0..1")
        if end is not None and (not _is_num(end) or not 0 <= end <= 1):
            errors.append("environment.json: fog.end must be in 0..1")
        if _is_num(start) and _is_num(end) and start >= end:
            errors.append("environment.json: fog.start must be less than fog.end")
    tone = data.get("tone")
    if isinstance(tone, dict):
        for key in ("contrast", "saturation"):
            val = tone.get(key)
            if val is not None and (not _is_num(val) or val <= 0):
                errors.append(f"environment.json: tone.{key} must be > 0")
