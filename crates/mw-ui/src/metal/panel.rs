//! 库网金属工控面板、凹槽、读数铭牌、阈值条与语义角标（统一接入 [`ThemeTokens`]）。

use crate::draw::{Align, Color, Corners, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::tokens::{Radius, ThemeTokens, FONT_CAPTION, FONT_MICRO, FONT_TITLE};

/// 按外观返回面板圆角（经典档保持 `R0` 锐角，暗/浅档使用 `R3`）。
pub(crate) const fn panel_radius(look: Look) -> Corners {
    if matches!(look, Look::Classic) {
        Radius::R0.corners()
    } else {
        Radius::R3.corners()
    }
}

/// 按外观返回凹槽/微进度条圆角（经典档保持 `R0`，暗/浅档使用 `R1`）。
pub(crate) const fn slot_radius(look: Look) -> Corners {
    if matches!(look, Look::Classic) {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    }
}

/// 按占用比例与阈值返回语义色（达到 `danger_at` 取危险绯红，达到 `amber_at` 取琥珀警告色）。
pub fn threshold_color(
    tokens: &ThemeTokens,
    frac: f32,
    amber_at: f32,
    danger_at: f32,
    normal: Color,
) -> Color {
    if !frac.is_finite() {
        return normal;
    }
    if frac >= danger_at {
        tokens.func_danger.fg
    } else if frac >= amber_at {
        tokens.func_power.fg
    } else {
        normal
    }
}

/// 精密冷钢终端主面板：无角铆钉，使用 `surface_console` 底面、左上 1px 高光与顶部暖铜/库网幽紫功能线。
pub fn metal_panel(out: &mut DrawList, rect: Rect, title: &str) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = panel_radius(out.look);
    out.skin("panel_console", rect, |out| {
        out.fill_rounded(rect, rad, tokens.surface_console);
        out.highlight_edge(rect, rad, tokens.border_highlight);
        out.frame_rounded(rect, rad, tokens.border_default, 1.0);
    });

    if out.look == Look::Glass {
        // 只留标题字，不要细线和铭牌底。
        out.styled_text(
            rect.x + 10.0,
            rect.y + 7.0,
            title,
            FONT_TITLE,
            FontStyle::Semibold,
            Some((rect.w - 20.0).clamp(0.0, 84.0)),
            tokens.text_primary,
            Align::Left,
        );
        return;
    }

    // 顶部细功能线：左侧为暖铜强调段，右侧延展为库网幽紫细线。
    let line_x = rect.x + 96.0;
    let line_w = (rect.w - 104.0).max(0.0);
    if line_w > 0.0 {
        let copper_w = (line_w * 0.28).clamp(8.0, 48.0).min(line_w);
        out.fill(
            Rect::new(line_x, rect.y + 4.0, copper_w, 2.0),
            tokens.accent_primary.fg,
        );
        let vault_w = (line_w - copper_w - 2.0).max(0.0);
        if vault_w > 0.0 {
            out.fill(
                Rect::new(line_x + copper_w + 2.0, rect.y + 4.5, vault_w, 1.0),
                tokens.func_vault.border,
            );
        }
    }

    // 左上角标题铭牌页签。
    let tab_w = (rect.w - 8.0).clamp(0.0, 88.0);
    let tab = Rect::new(rect.x + 4.0, rect.y + 4.0, tab_w, 20.0);
    let tab_rad = slot_radius(out.look);
    out.fill_rounded(tab, tab_rad, tokens.surface_recessed);
    out.frame_rounded(tab, tab_rad, tokens.border_subtle, 1.0);
    if tab.w >= 14.0 {
        out.fill(
            Rect::new(tab.x + 2.0, tab.y + 4.0, 2.0, (tab.h - 8.0).max(0.0)),
            tokens.func_vault.fg,
        );
        out.styled_text(
            tab.x + 8.0,
            tab.y + (tab.h - FONT_CAPTION) * 0.5,
            title,
            FONT_CAPTION,
            FontStyle::Semibold,
            Some((tab.w - 12.0).max(0.0)),
            tokens.text_primary,
            Align::Left,
        );
    }
}

/// 内凹槽位：物品格、盘位与机柜插槽共用（`surface_recessed` 底 + `border_subtle` / `func_vault` 悬停边）。
pub fn well(out: &mut DrawList, rect: Rect, hover: bool) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = slot_radius(out.look);
    let bg = if hover {
        tokens.surface_elevated
    } else {
        tokens.surface_recessed
    };
    let border = if hover {
        tokens.func_vault.border
    } else {
        tokens.border_subtle
    };
    out.skin(if hover { "slot_hover" } else { "slot" }, rect, |out| {
        out.fill_rounded(rect, rad, bg);
        out.frame_rounded(rect, rad, border, 1.0);
    });
}

/// 结构化冷钢读数铭牌（取代旧版黄铜铭牌）。
pub fn plate(out: &mut DrawList, rect: Rect, label: &str) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = slot_radius(out.look);
    out.skin("panel_inset", rect, |out| {
        out.fill_rounded(rect, rad, tokens.surface_recessed);
        out.frame_rounded(rect, rad, tokens.border_subtle, 1.0);
    });
    if rect.w >= 10.0 {
        out.fill(
            Rect::new(rect.x + 2.0, rect.y + 4.0, 2.0, (rect.h - 8.0).max(0.0)),
            tokens.accent_primary.fg,
        );
    }
    out.styled_text(
        rect.x + 8.0,
        rect.y + (rect.h - FONT_CAPTION) * 0.5,
        label,
        FONT_CAPTION,
        FontStyle::MonoNumeric,
        Some((rect.w - 12.0).max(0.0)),
        tokens.text_primary,
        Align::Left,
    );
}

/// 横向微进度条（`E0` 内凹底 + 语义填充 + 顶边 1px 高光）。
pub fn metal_bar(out: &mut DrawList, rect: Rect, fraction: f32, color: Color) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = slot_radius(out.look);
    out.skin("bar_bg", rect, |out| {
        out.fill_rounded(rect, rad, tokens.surface_recessed);
        out.frame_rounded(rect, rad, tokens.border_subtle, 1.0);
    });
    let f = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let inner = rect.inset(1.0);
    if f > 0.0 && inner.w > 0.0 && inner.h > 0.0 {
        let fw = (inner.w * f).max(1.0).min(inner.w);
        let fill_r = Rect::new(inner.x, inner.y, fw, inner.h);
        out.skin("bar_progress", fill_r, |out| {
            out.fill(fill_r, color);
            if fill_r.h >= 3.0 {
                out.fill(
                    Rect::new(fill_r.x, fill_r.y, fill_r.w, 1.0),
                    tokens.text_primary.with_alpha(96),
                );
            }
        });
    }
}

/// 竖向高对比容量条（自下向上填充，可选四分位刻度线）。
pub fn metal_vbar(out: &mut DrawList, rect: Rect, fraction: f32, color: Color, ticks: bool) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = slot_radius(out.look);
    out.skin("bar_energy_frame", rect, |out| {
        out.fill_rounded(rect, rad, tokens.surface_recessed);
        out.frame_rounded(rect, rad, tokens.border_default, 1.0);
    });
    let inner = rect.inset(1.0);
    if inner.w > 0.0 && inner.h > 0.0 {
        let f = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if f > 0.0 {
            let fh = (inner.h * f).max(2.0).min(inner.h);
            let fill_r = Rect::new(inner.x, inner.bottom() - fh, inner.w, fh);
            out.fill(fill_r, color);
            out.fill(
                Rect::new(fill_r.x, fill_r.y, fill_r.w, 1.0),
                tokens.text_primary.with_alpha(150),
            );
        }
        if ticks {
            let tc = tokens.border_highlight.with_alpha(145);
            let tw = (inner.w * 0.35).clamp(3.0, 8.0).min(inner.w);
            for step in [0.25_f32, 0.5, 0.75] {
                let ty = inner.bottom() - inner.h * step;
                out.fill(Rect::new(inner.x, ty, tw, 1.0), tc);
                out.fill(Rect::new(inner.right() - tw, ty, tw, 1.0), tc);
            }
        }
    }
}

/// 紧凑语义角标胶囊（如卡单原因、空卡余量、插槽满载计数）。
pub fn metal_badge(
    out: &mut DrawList,
    rect: Rect,
    text: &str,
    fg: Color,
    bg: Color,
    border: Color,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let rad = slot_radius(out.look);
    out.fill_rounded(rect, rad, bg);
    out.frame_rounded(rect, rad, border, 1.0);
    let size = FONT_MICRO.min((rect.h - 2.0).max(8.0));
    out.styled_text(
        rect.x + rect.w * 0.5,
        rect.y + (rect.h - size) * 0.5,
        text,
        size,
        FontStyle::Semibold,
        Some((rect.w - 4.0).max(0.0)),
        fg,
        Align::Center,
    );
}
