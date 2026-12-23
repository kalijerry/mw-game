"""High-craft nine-slice panels, scene-specific shells, tooltips, and porcelain light variants."""
from pack_gui_kit import (
    CU, D, L, PRC,
    bevel_box, chamfer_corners, corner_clasps, fill_rect, grain_interior, px, scale_px, stroke_rect,
)


def _panel_dark():
    img = bevel_box(24, 24, D["base"], D["out"], D["lit"], D["edge"], spec=D["spec"], inner_rim=D["sub"])
    grain_interior(img, 4, 4, 20, 20, D["base_hi"], D["base_lo"], seed=31)
    corner_clasps(img, CU[4], CU[3], CU[1], inset=2)
    return img


def _panel_inset_dark():
    img = bevel_box(24, 24, D["rec"], D["out"], D["rec_in"], D["sub"], notch=False, inner_rim=D["base_lo"])
    grain_interior(img, 4, 4, 20, 20, D["base_lo"], D["rec_in"], seed=43)
    return img


def _tooltip_dark():
    img = bevel_box(24, 24, D["tip"], D["out"], CU[2], CU[1], spec=CU[4], inner_rim=D["edge"])
    for x, y in ((2, 2), (21, 2), (2, 21), (21, 21)):
        px(img, x, y, CU[4])
    return img


def _panel_menu_dark():
    img = bevel_box(24, 24, D["menu"], D["out"], D["lit"], D["edge"], spec=CU[5], inner_rim=CU[1])
    fill_rect(img, 5, 2, 19, 3, CU[3])
    fill_rect(img, 5, 3, 19, 4, CU[1])
    grain_interior(img, 4, 5, 20, 20, D["base_hi"], D["base_lo"], seed=51)
    corner_clasps(img, CU[5], CU[3], CU[1], inset=2)
    return img


def _panel_workbench_dark():
    img = bevel_box(24, 24, D["wood_bg"], D["out"], D["wood_hi"], D["wood_dk"], spec=CU[4], inner_rim=D["wood_mid"])
    for x in (6, 10, 14, 17):
        px(img, x, 2, D["wood_dk"])
        px(img, x, 21, D["wood_dk"])
    grain_interior(img, 4, 4, 20, 20, D["base"], D["rec"], seed=67)
    corner_clasps(img, D["spec"], D["lit"], D["sub"], inset=2)
    for x, y in ((3, 3), (20, 3), (3, 20), (20, 20)):
        px(img, x, y, CU[3])
    return img


def _panel_console_dark():
    img = bevel_box(24, 24, D["cons"], D["out"], D["lit"], D["edge"], spec=D["spec"], inner_rim=D["sub"])
    for y in (6, 10, 14, 17):
        fill_rect(img, 4, y, 20, y + 1, D["cons_hi"])
    grain_interior(img, 4, 4, 20, 20, D["cons_hi"], D["cons_lo"], seed=73, hi_th=0.92, lo_th=0.08)
    corner_clasps(img, D["spec"], D["mid"], D["edge"], inset=2)
    px(img, 4, 2, PRC[2])
    px(img, 19, 2, CU[3])
    return img


def _panel_enchant_dark():
    img = bevel_box(24, 24, D["ench_bg"], D["out"], D["ench_mid"], D["ench_dk"], spec=D["ench_gl"], inner_rim=D["ench_dk"])
    grain_interior(img, 4, 4, 20, 20, D["ench_dk"], D["rec_in"], seed=89)
    corner_clasps(img, D["ench_gl"], D["ench_hi"], D["ench_mid"], inset=2)
    for x in (8, 11, 12, 15):
        px(img, x, 2, D["ench_hi"])
        px(img, x, 21, D["ench_mid"])
    return img


def _panel_forge_dark():
    img = bevel_box(24, 24, D["forge_bg"], D["out"], D["forge_mid"], D["forge_dk"], spec=D["forge_gl"], inner_rim=D["forge_dk"])
    for x in (5, 9, 14, 18):
        px(img, x, 1, D["forge_dk"])
        px(img, x, 22, D["out"])
    grain_interior(img, 4, 4, 20, 20, D["base_lo"], D["rec_in"], seed=97)
    corner_clasps(img, D["forge_gl"], D["forge_hi"], D["forge_mid"], inset=2)
    return img


def _panel_cockpit_dark():
    img = bevel_box(24, 24, D["cockpit"], D["out"], D["lit"], D["edge"], spec=PRC[2], inner_rim=D["sub"])
    for i in (7, 11, 12, 16):
        px(img, i, 2, D["lit"])
        px(img, 2, i, D["lit"])
    corner_clasps(img, D["spec"], D["mid"], D["edge"], inset=2)
    return img


def _panel_modal_dark():
    img = bevel_box(24, 24, D["elev"], D["out"], CU[3], D["edge"], spec=CU[5], inner_rim=D["sub"])
    stroke_rect(img, 3, 3, 21, 21, D["base"])
    grain_interior(img, 4, 4, 20, 20, D["elev_hi"], D["elev_lo"], seed=107)
    corner_clasps(img, CU[5], CU[3], CU[1], inset=2)
    return img


def _panel_hud_dark():
    img = bevel_box(20, 20, D["hud"], D["out"], D["lit"], D["edge"], spec=D["spec"])
    for x, y in ((2, 2), (17, 2), (2, 17), (17, 17)):
        px(img, x, y, CU[2])
    return img


def _toast_frame_dark():
    img = bevel_box(20, 20, D["toast"], D["out"], D["lit"], D["edge"], spec=CU[4], inner_rim=D["sub"])
    for x, y in ((2, 2), (17, 2), (2, 17), (17, 17)):
        px(img, x, y, CU[3])
    return img


def _minimap_frame_dark():
    img = bevel_box(24, 24, D["map"], D["out"], CU[2], D["edge"], spec=CU[4], inner_rim=D["sub"])
    corner_clasps(img, CU[4], CU[3], CU[1], inset=2)
    for x, y in ((11, 1), (12, 1), (11, 22), (12, 22), (1, 11), (1, 12), (22, 11), (22, 12)):
        px(img, x, y, CU[4])
    return img


def _look_card_dark():
    img = bevel_box(20, 20, D["card"], D["out"], D["lit"], D["edge"], spec=D["spec"], inner_rim=D["sub"])
    px(img, 2, 2, CU[3])
    px(img, 17, 2, CU[3])
    return img


# ---- 浅色「瓷昼」安全变体（全套满足 WCAG >= 4.5:1） ----

def _panel_light():
    img = bevel_box(24, 24, L["base"], L["out"], L["lit"], L["shad"], spec=L["lit"], inner_rim=L["sub"])
    grain_interior(img, 4, 4, 20, 20, L["base_hi"], L["base_lo"], seed=31)
    corner_clasps(img, L["cu_hi"], L["cu"], L["cu_dk"], inset=2)
    return img


def _panel_inset_light():
    img = bevel_box(24, 24, L["rec"], L["edge"], L["rec_in"], L["lit"], notch=False, inner_rim=L["base_lo"])
    grain_interior(img, 4, 4, 20, 20, L["base_lo"], L["rec_in"], seed=43)
    return img


def _tooltip_light():
    img = bevel_box(24, 24, L["tip"], L["cu_dk"], L["cu_hi"], L["cu"], spec=L["lit"], inner_rim=L["sub"])
    for x, y in ((2, 2), (21, 2), (2, 21), (21, 21)):
        px(img, x, y, L["cu"])
    return img


def _panel_scene_light(bg, trim_hi, trim_dk, seed, accent=None, size=24):
    img = bevel_box(size, size, bg, L["out"], L["lit"], L["shad"], spec=L["lit"], inner_rim=L["sub"])
    grain_interior(img, 4, 4, size - 4, size - 4, L["elev"], L["base_lo"], seed=seed, hi_th=0.92, lo_th=0.08)
    if size >= 24:
        corner_clasps(img, trim_hi, accent or trim_dk, trim_dk, inset=2)
    else:
        for x, y in ((2, 2), (size - 3, 2), (2, size - 3), (size - 3, size - 3)):
            px(img, x, y, trim_dk)
    return img


def panel_tiles(k=1):
    dark = {
        "panel": _panel_dark(),
        "panel_inset": _panel_inset_dark(),
        "tooltip": _tooltip_dark(),
        "panel_menu": _panel_menu_dark(),
        "panel_workbench": _panel_workbench_dark(),
        "panel_console": _panel_console_dark(),
        "panel_enchant": _panel_enchant_dark(),
        "panel_forge": _panel_forge_dark(),
        "panel_cockpit": _panel_cockpit_dark(),
        "panel_modal": _panel_modal_dark(),
        "panel_hud": _panel_hud_dark(),
        "toast_frame": _toast_frame_dark(),
        "minimap_frame": _minimap_frame_dark(),
        "look_card": _look_card_dark(),
    }
    light = {
        "panel_light": _panel_light(),
        "panel_inset_light": _panel_inset_light(),
        "tooltip_light": _tooltip_light(),
        "panel_menu_light": _panel_scene_light(L["menu"], L["cu_gl"], L["cu_dk"], 51, L["cu"]),
        "panel_workbench_light": _panel_scene_light(L["base"], L["wood_hi"], L["wood_dk"], 67),
        "panel_console_light": _panel_scene_light(L["cons"], L["lit"], L["out"], 73, L["edge"]),
        "panel_enchant_light": _panel_scene_light(L["base"], L["ench_hi"], L["ench_dk"], 89),
        "panel_forge_light": _panel_scene_light(L["base"], L["forge_hi"], L["forge_dk"], 97),
        "panel_cockpit_light": _panel_scene_light(L["cockpit"], L["lit"], L["out"], 101),
        "panel_modal_light": _panel_scene_light(L["elev"], L["cu_gl"], L["cu_dk"], 107, L["cu"]),
        "panel_hud_light": _panel_scene_light(L["hud"], L["cu_hi"], L["cu"], 113, size=20),
        "toast_frame_light": _panel_scene_light(L["toast"], L["cu_hi"], L["cu"], 127, size=20),
        "minimap_frame_light": _panel_scene_light(L["map"], L["cu_gl"], L["cu_dk"], 131, L["cu"]),
        "look_card_light": _panel_scene_light(L["card"], L["cu_hi"], L["cu"], 137, size=20),
    }
    # 细化轻盈菜单顶沿铜线
    fill_rect(light["panel_menu_light"], 5, 2, 19, 3, L["cu"])
    chamfer_corners(light["panel_menu_light"])
    return {name: scale_px(img, k) for name, img in {**dark, **light}.items()}
