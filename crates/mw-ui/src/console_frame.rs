//! 「暮锻曜仪」精密工控层共享绘制原语：冷钢底板、语义徽章、分段电量条与紧凑图标钮。
//!
//! 全部绘制函数严格零发声，自动适配暗色「暮锻」、浅色「瓷昼」与「经典」三套外观。

use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::pixel::{raised, RAISED};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Radius, SemanticColor, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};

/// 绘制精密工控模态压暗遮罩。
pub(crate) fn draw_console_scrim(out: &mut DrawList, size: (f32, f32)) {
    let tokens = out.look.tokens();
    out.fill(Rect::new(0.0, 0.0, size.0, size.1), tokens.bg_scrim);
}

/// 绘制「暮锻曜仪」精密工控主面板（冷钢板岩底 + 左上 1px 受光边 + 顶沿 2px 语义细条）。
pub(crate) fn draw_console_panel(
    out: &mut DrawList,
    rect: Rect,
    title: &str,
    accent: Option<Color>,
) {
    draw_console_panel_skinned(out, rect, title, accent, "panel_console");
}

/// 按指定皮肤槽位（如 `"panel_console"` / `"panel_forge"`）绘制精密工控主面板。
pub(crate) fn draw_console_panel_skinned(
    out: &mut DrawList,
    rect: Rect,
    title: &str,
    accent: Option<Color>,
    skin_key: &'static str,
) {
    let tokens = out.look.tokens();
    let accent_color = accent.unwrap_or(tokens.accent_primary.fg);
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R3.corners()
    };
    out.skin(skin_key, rect, |out| {
        if out.look == Look::Classic {
            raised(out, rect, RAISED);
        } else {
            out.fill_rounded(rect, rad, tokens.surface_console);
            out.highlight_edge(rect, rad, tokens.border_highlight);
            out.frame_rounded(rect, rad, tokens.border_default, 1.0);
        }
        let inner = rect.inset(1.0);
        if out.look == Look::Glass {
            // 大圆角装不下贴边的通长色条，改成标题下方的一小段。
            let mark = Rect::new(rect.x + PAD, rect.y + 23.0, 28.0_f32.min(inner.w), 2.0);
            out.fill(mark, accent_color);
        } else if inner.w > 0.0 && inner.h > 2.0 {
            out.fill(Rect::new(inner.x, inner.y, inner.w, 2.0), accent_color);
        }
        out.fill(
            Rect::new(
                rect.x + PAD,
                rect.y + 24.0,
                (rect.w - 2.0 * PAD).max(0.0),
                1.0,
            ),
            tokens.border_subtle,
        );
    });
    out.styled_text(
        rect.x + PAD,
        rect.y + 6.0,
        title,
        FONT_TITLE,
        FontStyle::Semibold,
        Some((rect.w - 2.0 * PAD).max(0.0)),
        tokens.text_primary,
        Align::Left,
    );
}

/// 绘制工控内凹信息卡片（用于只读仪表读数、槽位分组与状态提示条）。
pub(crate) fn draw_console_card(out: &mut DrawList, rect: Rect, highlight_border: Option<Color>) {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    out.skin("panel_inset", rect, |out| {
        out.fill_rounded(rect, rad, tokens.surface_recessed);
        out.frame_rounded(
            rect,
            rad,
            highlight_border.unwrap_or(tokens.border_subtle),
            if highlight_border.is_some() { 1.5 } else { 1.0 },
        );
    });
}

/// 绘制带语义色浅底、描边与矢量图标的胶囊徽章。
pub(crate) fn draw_icon_badge(
    out: &mut DrawList,
    rect: Rect,
    icon: Option<IconKind>,
    text: &str,
    sem: SemanticColor,
    mono: bool,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    out.fill_rounded(rect, rad, sem.bg);
    out.frame_rounded(rect, rad, sem.border, 1.0);
    let mut tx = rect.x + 5.0;
    if let Some(kind) = icon {
        let icon_s = (rect.h - 6.0).clamp(8.0, 12.0);
        out.icon(
            Rect::new(tx, rect.y + (rect.h - icon_s) * 0.5, icon_s, icon_s),
            kind,
            sem.fg,
        );
        tx += icon_s + 4.0;
    }
    let avail = (rect.right() - tx - 4.0).max(0.0);
    if !text.is_empty() && avail > 2.0 {
        let size = if rect.h < 18.0 {
            FONT_MICRO
        } else {
            FONT_CAPTION
        };
        out.styled_text(
            tx,
            rect.y + (rect.h - size) * 0.5,
            text,
            size,
            if mono {
                FontStyle::MonoNumeric
            } else {
                FontStyle::Semibold
            },
            Some(avail),
            sem.fg,
            Align::Left,
        );
    }
}

/// 居中的文字左边还放不放得下图标；「玻璃」放不下就不画，其他外观照旧。
fn icon_fits(look: Look, rect: Rect, label: &str, icon: f32) -> bool {
    let text = crate::widgets::text_width_at(label, FONT_TITLE);
    look != Look::Glass || (rect.w - text) * 0.5 >= icon + 7.0
}

/// 绘制工控标准按钮（可选左侧小图标，透传至 `draw_button` 保持全外观一致）。
pub(crate) fn draw_console_button(
    out: &mut DrawList,
    rect: Rect,
    label: &str,
    variant: ButtonVariant,
    icon: Option<IconKind>,
    hover: bool,
    enabled: bool,
) {
    let tokens = out.look.tokens();
    let opts = ButtonOptions {
        variant,
        state: ButtonState {
            hover,
            enabled,
            ..ButtonState::default()
        },
        ..ButtonOptions::default()
    };
    draw_button(out, rect, label, &opts);
    if let Some(kind) = icon {
        let icon_s = (rect.h - 10.0).clamp(9.0, 12.0);
        let color = if !enabled {
            tokens.text_disabled
        } else if variant == ButtonVariant::Primary {
            tokens.text_on_accent
        } else if variant == ButtonVariant::Danger {
            tokens.func_danger.fg
        } else {
            tokens.text_secondary
        };
        if label.is_empty() {
            out.icon(
                Rect::new(
                    rect.x + (rect.w - icon_s) * 0.5,
                    rect.y + (rect.h - icon_s) * 0.5,
                    icon_s,
                    icon_s,
                ),
                kind,
                color,
            );
        } else if rect.w >= 46.0 && icon_fits(out.look, rect, label, icon_s) {
            out.icon(
                Rect::new(
                    rect.x + 5.0,
                    rect.y + (rect.h - icon_s) * 0.5,
                    icon_s,
                    icon_s,
                ),
                kind,
                color,
            );
        }
    }
}

/// 绘制高对比分段电量/充放条（适用于储能柜与抽水蓄能站）。
pub(crate) fn draw_segmented_bar(
    out: &mut DrawList,
    rect: Rect,
    frac: f32,
    segments: usize,
    fill_color: Color,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    out.skin("bar_energy_frame", rect, |out| {
        out.fill_rounded(rect, rad, tokens.surface_recessed);
        out.frame_rounded(rect, rad, tokens.border_default, 1.0);
    });
    let inner = rect.inset(2.0);
    let segs = segments.max(1);
    let gap = 2.0;
    let seg_w = ((inner.w - gap * (segs.saturating_sub(1)) as f32) / segs as f32).max(1.0);
    let clamped = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let lit = clamped * segs as f32;
    for i in 0..segs {
        let x = inner.x + i as f32 * (seg_w + gap);
        let cell = Rect::new(x, inner.y, seg_w, inner.h);
        let fill_f = (lit - i as f32).clamp(0.0, 1.0);
        if fill_f > 0.0 {
            let w = (cell.w * fill_f).max(1.0);
            out.fill(Rect::new(cell.x, cell.y, w, cell.h), fill_color);
        } else {
            out.fill(cell, tokens.border_subtle.with_alpha(90));
        }
    }
}
