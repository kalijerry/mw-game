"""Pixel-art buttons, slots, hotbar, tabs, toggles, scrollbars, and progress/fluid/energy bars."""
from pack_gui_kit import (
    CU, D, DNG, FLU, L, LOG, PRC, PWR,
    bevel_box, chamfer_corners, fill_rect, grain_interior, img_new, px, scale_px, stroke_rect,
)


def _btn(fill, hi, lo, out, spec=None, pressed=False, accent_pip=None):
    if pressed:
        img = bevel_box(24, 24, fill, out, lo, hi, spec=None)
        fill_rect(img, 2, 2, 22, 3, lo)
    else:
        img = bevel_box(24, 24, fill, out, hi, lo, spec=spec)
        fill_rect(img, 2, 21, 22, 22, lo)
    if accent_pip is not None:
        for x, y in ((3, 3), (20, 3), (3, 20), (20, 20)):
            px(img, x, y, accent_pip)
    return img


def _slot_dark(state):
    if state == "selected":
        img = img_new(22, 22)
        stroke_rect(img, 0, 0, 22, 22, CU[3])
        stroke_rect(img, 1, 1, 21, 21, CU[1])
        fill_rect(img, 2, 2, 20, 20, D["rec"])
        fill_rect(img, 2, 2, 20, 3, D["rec_in"])
        fill_rect(img, 2, 2, 3, 20, D["rec_in"])
        fill_rect(img, 0, 0, 22, 1, CU[4])
        fill_rect(img, 0, 0, 1, 22, CU[4])
        for x, y in ((0, 0), (21, 0), (0, 21), (21, 21)):
            px(img, x, y, CU[5])
        return img
    fill = D["elev"] if state == "hover" else D["rec"]
    hi = D["lit"] if state == "hover" else D["rec_in"]
    lo = D["spec"] if state == "hover" else D["sub"]
    img = bevel_box(20, 20, fill, D["out"], hi, lo, notch=False)
    grain_interior(img, 3, 3, 17, 17, D["base_lo"], D["rec_in"], seed=19, hi_th=0.92, lo_th=0.08)
    if state == "hover":
        stroke_rect(img, 1, 1, 19, 19, CU[3])
    return img


def _slot_light(state):
    if state == "selected":
        img = img_new(22, 22)
        stroke_rect(img, 0, 0, 22, 22, L["cu"])
        stroke_rect(img, 1, 1, 21, 21, L["cu_dk"])
        fill_rect(img, 2, 2, 20, 20, L["rec"])
        fill_rect(img, 0, 0, 22, 1, L["cu_hi"])
        fill_rect(img, 0, 0, 1, 22, L["cu_hi"])
        for x, y in ((0, 0), (21, 0), (0, 21), (21, 21)):
            px(img, x, y, L["cu_gl"])
        return img
    fill = L["elev"] if state == "hover" else L["rec"]
    img = bevel_box(20, 20, fill, L["edge"], L["rec_in"], L["lit"], notch=False)
    if state == "hover":
        stroke_rect(img, 1, 1, 19, 19, L["cu"])
    return img


def _hotbar_tray(dark=True):
    bg = D["hud"] if dark else L["hud"]
    out = D["out"] if dark else L["out"]
    hi = D["lit"] if dark else L["lit"]
    lo = D["edge"] if dark else L["shad"]
    cu_hi = CU[4] if dark else L["cu_hi"]
    cu_dk = CU[1] if dark else L["cu_dk"]
    img = bevel_box(32, 24, bg, out, hi, lo, spec=cu_hi, inner_rim=D["sub"] if dark else L["sub"])
    for x in (3, 4, 27, 28):
        fill_rect(img, x, 3, x + 1, 21, cu_dk)
    for x, y in ((3, 4), (3, 19), (28, 4), (28, 19)):
        px(img, x, y, cu_hi)
    return img


def _hotbar_selected(dark=True):
    c_hi = CU[5] if dark else L["cu_gl"]
    c_mid = CU[3] if dark else L["cu"]
    c_dk = CU[1] if dark else L["cu_dk"]
    img = img_new(24, 24)
    stroke_rect(img, 0, 0, 24, 24, D["out"] if dark else L["out"])
    stroke_rect(img, 1, 1, 23, 23, c_mid)
    stroke_rect(img, 2, 2, 22, 22, c_dk)
    fill_rect(img, 1, 1, 23, 2, c_hi)
    fill_rect(img, 1, 1, 2, 23, c_hi)
    chamfer_corners(img)
    for x, y in ((2, 2), (21, 2), (2, 21), (21, 21)):
        px(img, x, y, c_hi)
    return img


def _tab(active, dark=True):
    if dark:
        bg = D["elev"] if active else D["base_lo"]
        hi = D["lit"] if active else D["sub"]
        img = bevel_box(20, 20, bg, D["out"], hi, D["edge"], spec=CU[4] if active else None)
        if active:
            fill_rect(img, 2, 1, 18, 3, CU[3])
            fill_rect(img, 2, 1, 18, 2, CU[4])
            fill_rect(img, 1, 18, 19, 20, bg)
        return img
    bg = L["elev"] if active else L["rec"]
    img = bevel_box(20, 20, bg, L["out"], L["lit"], L["shad"])
    if active:
        fill_rect(img, 2, 1, 18, 3, L["cu"])
        fill_rect(img, 1, 18, 19, 20, bg)
    return img


def _toggle_track(on, dark=True):
    if dark:
        fill = CU[2] if on else D["rec"]
        hi = CU[4] if on else D["rec_in"]
        lo = CU[1] if on else D["sub"]
        return bevel_box(24, 12, fill, D["out"], hi, lo)
    fill = L["cu"] if on else L["rec"]
    hi = L["cu_hi"] if on else L["rec_in"]
    lo = L["cu_dk"] if on else L["lit"]
    return bevel_box(24, 12, fill, L["out"], hi, lo)


def _toggle_knob(dark=True):
    fill = D["lit"] if dark else L["elev"]
    hi = D["spec"] if dark else L["lit"]
    lo = D["base"] if dark else L["shad"]
    img = bevel_box(12, 12, fill, D["out"] if dark else L["out"], hi, lo, spec=CU[5] if dark else L["lit"])
    fill_rect(img, 4, 4, 8, 8, CU[4] if dark else L["cu"])
    px(img, 4, 4, CU[5] if dark else L["cu_gl"])
    return img


def _scroll_bar(is_thumb, dark=True):
    if not is_thumb:
        return bevel_box(8, 16, D["rec"] if dark else L["rec"], D["out"] if dark else L["edge"],
                         D["rec_in"] if dark else L["rec_in"], D["sub"] if dark else L["lit"], notch=False)
    fill = D["mid"] if dark else L["shad"]
    hi = D["spec"] if dark else L["lit"]
    lo = D["base"] if dark else L["out"]
    img = bevel_box(8, 16, fill, D["out"] if dark else L["out"], hi, lo, notch=True)
    for y in (6, 8, 10):
        fill_rect(img, 2, y, 6, y + 1, CU[3] if dark else L["cu"])
    return img


def _bar_fill(ramp_colors, hgt=8):
    img = img_new(16, hgt)
    fill_rect(img, 0, 0, 16, hgt, ramp_colors[1])
    fill_rect(img, 0, 1, 16, max(2, hgt - 2), ramp_colors[2])
    fill_rect(img, 0, 1, 16, 2, ramp_colors[3])
    if hgt >= 8:
        fill_rect(img, 0, hgt - 2, 16, hgt - 1, ramp_colors[0])
    for x in (3, 7, 11, 15):
        px(img, x, 1, (255, 255, 255, 160))
    return img


def _bar_frame(w, hgt, rim, ticks_vertical=False, dark=True):
    bg = D["rec"] if dark else L["rec"]
    out = D["out"] if dark else L["out"]
    img = bevel_box(w, hgt, bg, out, rim, rim, notch=False)
    if ticks_vertical:
        for y in (6, 12, 18):
            fill_rect(img, 1, y, 4, y + 1, rim)
            fill_rect(img, w - 4, y, w - 1, y + 1, rim)
    else:
        for x in (6, 12, 18):
            if x < w - 2:
                px(img, x, 1, rim)
                px(img, x, hgt - 2, rim)
    return img


def control_tiles(k=1):
    dark = {
        "button": _btn(D["elev"], D["lit"], D["base_lo"], D["out"], D["spec"]),
        "button_hover": _btn(D["elev_hi"], CU[3], D["base"], D["out"], CU[5], accent_pip=CU[3]),
        "button_pressed": _btn(D["base"], D["mid"], D["rec_in"], D["out"], pressed=True),
        "button_disabled": _btn(D["dis_bg"], D["dis_hi"], D["dis_lo"], D["out"]),
        "button_primary": _btn(CU[2], CU[4], CU[0], D["out"], CU[5], accent_pip=CU[4]),
        "button_primary_hover": _btn(CU[3], CU[5], CU[1], D["out"], (255, 245, 220, 255), accent_pip=CU[5]),
        "button_primary_pressed": _btn(CU[1], CU[3], CU[0], D["out"], pressed=True),
        "button_danger": _btn(DNG[1], DNG[3], DNG[0], D["out"], DNG[4], accent_pip=DNG[3]),
        "button_danger_hover": _btn(DNG[2], DNG[4], DNG[1], D["out"], (255, 224, 220, 255), accent_pip=DNG[4]),
        "button_danger_pressed": _btn(DNG[0], DNG[2], D["out"], D["out"], pressed=True),
        "slot": _slot_dark("normal"),
        "slot_hover": _slot_dark("hover"),
        "slot_selected": _slot_dark("selected"),
        "hotbar_tray": _hotbar_tray(True),
        "hotbar_selected": _hotbar_selected(True),
        "tab": _tab(False, True),
        "tab_active": _tab(True, True),
        "toggle_off": _toggle_track(False, True),
        "toggle_on": _toggle_track(True, True),
        "toggle_knob": _toggle_knob(True),
        "scroll_track": _scroll_bar(False, True),
        "scroll_thumb": _scroll_bar(True, True),
        "bar_bg": bevel_box(20, 10, D["rec"], D["out"], D["rec_in"], D["sub"], notch=False),
        "bar_energy": _bar_fill(PWR),
        "bar_progress": _bar_fill(PRC),
        "bar_good": _bar_fill(LOG),
        "bar_warn": _bar_fill(DNG[1:]),
        "bar_fluid_frame": _bar_frame(16, 24, D["lit"], ticks_vertical=True, dark=True),
        "bar_fluid_fill": _bar_fill(FLU, hgt=12),
        "bar_energy_frame": _bar_frame(24, 10, CU[2], dark=True),
        "bar_xp_bg": _bar_frame(24, 8, D["sub"], dark=True),
        "bar_xp_fill": _bar_fill(LOG, hgt=6),
        "bar_shield_frame": _bar_frame(24, 10, FLU[2], dark=True),
        "bar_elite_frame": _bar_frame(24, 12, DNG[3], dark=True),
    }
    light = {
        "button_light": _btn(L["elev"], L["lit"], L["shad"], L["out"], L["lit"]),
        "button_hover_light": _btn(L["elev_hi"], L["cu_hi"], L["shad"], L["cu_dk"], L["lit"], accent_pip=L["cu"]),
        "button_pressed_light": _btn(L["rec"], L["elev"], L["edge"], L["out"], pressed=True),
        "button_disabled_light": _btn(L["dis_bg"], L["dis_hi"], L["dis_lo"], L["edge"]),
        "button_primary_light": _btn(L["cu"], L["cu_hi"], L["cu_dk"], L["cu_dk"], L["cu_gl"]),
        "button_primary_hover_light": _btn(L["cu_hi"], L["cu_gl"], L["cu_dk"], L["cu_dk"], L["lit"]),
        "button_primary_pressed_light": _btn(L["cu_dk"], L["cu"], L["out"], L["cu_dk"], pressed=True),
        "button_danger_light": _btn(L["dng_bg"], L["dng_hi"], L["dng_dk"], L["dng_dk"], L["lit"]),
        "button_danger_hover_light": _btn(L["dng"], L["dng_hi"], L["dng_dk"], L["dng_dk"], L["lit"]),
        "button_danger_pressed_light": _btn(L["dng_dk"], L["dng"], L["out"], L["dng_dk"], pressed=True),
        "slot_light": _slot_light("normal"),
        "slot_hover_light": _slot_light("hover"),
        "slot_selected_light": _slot_light("selected"),
        "hotbar_tray_light": _hotbar_tray(False),
        "hotbar_selected_light": _hotbar_selected(False),
        "tab_light": _tab(False, False),
        "tab_active_light": _tab(True, False),
        "toggle_off_light": _toggle_track(False, False),
        "toggle_on_light": _toggle_track(True, False),
        "toggle_knob_light": _toggle_knob(False),
        "scroll_track_light": _scroll_bar(False, False),
        "scroll_thumb_light": _scroll_bar(True, False),
        "bar_bg_light": bevel_box(20, 10, L["rec"], L["edge"], L["rec_in"], L["lit"], notch=False),
        "bar_fluid_frame_light": _bar_frame(16, 24, L["out"], ticks_vertical=True, dark=False),
        "bar_energy_frame_light": _bar_frame(24, 10, L["cu"], dark=False),
        "bar_xp_bg_light": _bar_frame(24, 8, L["edge"], dark=False),
        "bar_shield_frame_light": _bar_frame(24, 10, FLU[1], dark=False),
        "bar_elite_frame_light": _bar_frame(24, 12, L["dng"], dark=False),
    }
    return {name: scale_px(img, k) for name, img in {**dark, **light}.items()}
