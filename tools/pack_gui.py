"""Unified entry point for the default pack's 「暮锻曜仪」 pixel GUI skin and gui.json manifest.

Delegates texture generation to `pack_gui_panels`, `pack_gui_controls`, `pack_gui_icons`,
and `pack_gui_vitals` so every source module stays compact and deterministic across 16/32/64 px.
"""
from pack_gui_controls import control_tiles
from pack_gui_icons import ICON_KEYS, icon_tiles
from pack_gui_panels import panel_tiles
from pack_gui_vitals import vital_tiles
from pack_palette import TILE

# 9-slice specs at 16px base scale: name -> [top, right, bottom, left]
SLICED_ELEMENTS = {
    "panel": (6, 6, 6, 6),
    "panel_inset": (4, 4, 4, 4),
    "tooltip": (5, 5, 5, 5),
    "panel_menu": (6, 6, 6, 6),
    "panel_workbench": (6, 6, 6, 6),
    "panel_console": (6, 6, 6, 6),
    "panel_enchant": (6, 6, 6, 6),
    "panel_forge": (6, 6, 6, 6),
    "panel_cockpit": (6, 6, 6, 6),
    "panel_modal": (6, 6, 6, 6),
    "panel_hud": (5, 5, 5, 5),
    "toast_frame": (5, 5, 5, 5),
    "minimap_frame": (6, 6, 6, 6),
    "look_card": (5, 5, 5, 5),
    "button": (5, 5, 5, 5),
    "button_hover": (5, 5, 5, 5),
    "button_pressed": (5, 5, 5, 5),
    "button_disabled": (5, 5, 5, 5),
    "button_primary": (5, 5, 5, 5),
    "button_primary_hover": (5, 5, 5, 5),
    "button_primary_pressed": (5, 5, 5, 5),
    "button_danger": (5, 5, 5, 5),
    "button_danger_hover": (5, 5, 5, 5),
    "button_danger_pressed": (5, 5, 5, 5),
    "slot": (3, 3, 3, 3),
    "slot_hover": (3, 3, 3, 3),
    "slot_selected": (4, 4, 4, 4),
    "hotbar_tray": (5, 8, 5, 8),
    "hotbar_selected": (5, 5, 5, 5),
    "tab": (5, 5, 4, 5),
    "tab_active": (5, 5, 4, 5),
    "toggle_off": (4, 5, 4, 5),
    "toggle_on": (4, 5, 4, 5),
    "scroll_track": (3, 2, 3, 2),
    "scroll_thumb": (3, 2, 3, 2),
    "bar_bg": (2, 3, 2, 3),
    "bar_fluid_frame": (3, 3, 3, 3),
    "bar_energy_frame": (2, 3, 2, 3),
    "bar_xp_bg": (2, 3, 2, 3),
    "bar_shield_frame": (2, 3, 2, 3),
    "bar_elite_frame": (3, 4, 3, 4),
}

PLAIN_ELEMENTS = (
    "toggle_knob",
    "bar_energy",
    "bar_progress",
    "bar_good",
    "bar_warn",
    "bar_fluid_fill",
    "bar_xp_fill",
    "crosshair",
    "title_emblem",
    "vital_heart_full",
    "vital_heart_half",
    "vital_heart_empty",
    "vital_heart_burn_full",
    "vital_heart_burn_half",
    "vital_armor_full",
    "vital_armor_half",
    "vital_armor_empty",
    "vital_food_full",
    "vital_food_half",
    "vital_food_empty",
    "vital_air_full",
    "vital_air_pop",
)

# Elements that have a dedicated light ("瓷昼") porcelain texture `<name>_light.png`.
LIGHT_VARIANT_KEYS = tuple(SLICED_ELEMENTS.keys()) + ("toggle_knob",)


def gui_tiles(size=TILE):
    """Generates all default pack GUI textures at the requested tile scale (16/32/64)."""
    k = max(1, size // TILE)
    return {
        **panel_tiles(k),
        **control_tiles(k),
        **icon_tiles(k),
        **vital_tiles(k),
    }


def gui_manifest(k=1):
    """Builds the default pack gui.json manifest with elements, 24 icons, and light variant."""
    elements = {
        name: {"texture": name, "slice": [c * k for c in cut]}
        for name, cut in SLICED_ELEMENTS.items()
    }
    for name in PLAIN_ELEMENTS:
        elements[name] = {"texture": name}

    light_elements = {}
    for name in LIGHT_VARIANT_KEYS:
        spec = {"texture": f"{name}_light"}
        if name in SLICED_ELEMENTS:
            spec["slice"] = [c * k for c in SLICED_ELEMENTS[name]]
        light_elements[name] = spec

    icons = {key: {"texture": f"icon_{key}", "tint": False} for key in ICON_KEYS}

    return {
        "scale": 2 if k == 1 else 2 / k,
        "colors": {
            "text": "#e9e4d8",
            "text_dim": "#8d9aa2",
            "accent": "#e0883a",
            "warn": "#d9534f",
            "good": "#6cbf7a",
            "energy": "#e8c43a",
            "shadow": "#0e1418",
        },
        "elements": elements,
        "icons": icons,
        "variants": {
            "light": {
                "elements": light_elements,
            },
        },
    }
