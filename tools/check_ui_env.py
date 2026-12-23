"""Validates gui.json tokens, vector fonts (.ttf/.otf), and environment.json."""
import json
import re
from pathlib import Path

HEX6 = re.compile(r"^#[0-9a-fA-F]{6}$")
HEX6_OR_8 = re.compile(r"^#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$")
SFNT_MAGICS = (b"\x00\x01\x00\x00", b"OTTO", b"true", b"typ1", b"ttcf")


def _is_num(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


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
