//! 站点专题界面共享绘制原语：外壳面板、语义芯片、键值卡片、警示斜纹隔离区与物品徽章。
//!
//! 全部绘制函数严格零发声，自适应暗色「暮锻」、浅色「瓷昼」与「经典」三档外观。

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::machine::Tone;
use crate::pixel::{raised, RAISED};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Elevation, Radius, FONT_CAPTION, FONT_H2, FONT_MICRO};
use crate::widgets::{draw_button, text_width_at, ButtonOptions, ButtonState, ButtonVariant};
use mw_items::ItemId;

/// 返回当前外观对应的圆角半径（经典档保持 R0 硬边）。
pub(super) fn radius(out: &DrawList, r: Radius) -> crate::draw::Corners {
    if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        r.corners()
    }
}

/// 绘制站点主面板外壳、顶部强调条与标题/副徽章。
pub(super) fn draw_panel_shell(
    out: &mut DrawList,
    rect: Rect,
    title: &str,
    accent: Color,
    badge: Option<&str>,
) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let rad = radius(out, Radius::R3);
    if !classic {
        if let Some(sh) = Elevation::E3.shadow(rad) {
            out.shadow(rect, sh);
        }
    }
    out.skin("panel_console", rect, |out| {
        if classic {
            raised(out, rect, RAISED);
        } else {
            out.fill_rounded(rect, rad, tokens.surface_base.with_alpha(246));
            out.highlight_edge(rect, rad, tokens.border_highlight);
            out.frame_rounded(rect, rad, tokens.border_default, 1.5);
        }
    });
    // 顶部左侧专题强调竖标与发丝分割线。
    out.fill(Rect::new(rect.x + PAD, rect.y + 8.0, 3.0, 15.0), accent);
    let badge_w = badge.map_or(0.0, |b| {
        (crate::widgets::text_width_at(b, FONT_MICRO) + 16.0).clamp(52.0, 130.0)
    });
    let title_max = (rect.w - 2.0 * PAD - 12.0 - badge_w).max(60.0);
    out.styled_text(
        rect.x + PAD + 8.0,
        rect.y + 6.0,
        title,
        FONT_H2,
        FontStyle::Semibold,
        Some(title_max),
        tokens.text_primary,
        Align::Left,
    );
    if let Some(text) = badge {
        let br = Rect::new(rect.right() - PAD - badge_w, rect.y + 7.0, badge_w, 18.0);
        draw_chip(
            out,
            br,
            text,
            accent,
            accent.with_alpha(41),
            accent.with_alpha(140),
        );
    }
    out.fill(
        Rect::new(rect.x + PAD, rect.y + 28.0, rect.w - 2.0 * PAD, 1.0),
        tokens.border_subtle,
    );
}

/// 绘制语义圆角芯片（标签 / 状态 / 谐质余量）。
pub(super) fn draw_chip(
    out: &mut DrawList,
    rect: Rect,
    text: &str,
    fg: Color,
    bg: Color,
    border: Color,
) {
    let rad = radius(out, Radius::R1);
    out.fill_rounded(rect, rad, bg);
    out.frame_rounded(rect, rad, border, 1.0);
    out.styled_text(
        rect.x + rect.w * 0.5,
        rect.y + (rect.h - FONT_MICRO) * 0.5,
        text,
        FONT_MICRO,
        FontStyle::Semibold,
        Some((rect.w - 6.0).max(8.0)),
        fg,
        Align::Center,
    );
}

/// 根据 `Tone` 查询语义前景色、浅底与描边。
pub(super) fn tone_colors(out: &DrawList, tone: Tone) -> (Color, Color, Color) {
    let t = out.look.tokens();
    match tone {
        Tone::Running => (
            t.func_logistics.fg,
            t.func_logistics.bg,
            t.func_logistics.border,
        ),
        Tone::Waiting => (t.func_power.fg, t.func_power.bg, t.func_power.border),
        Tone::Blocked => (t.func_danger.fg, t.func_danger.bg, t.func_danger.border),
        Tone::Quiet => (t.text_secondary, t.surface_recessed, t.border_subtle),
    }
}

/// 绘制键值状态卡片：次要色标签 + 右对齐等宽读数 + 左侧语义色条。
pub(super) fn draw_kv_card(out: &mut DrawList, rect: Rect, label: &str, value: &str, tone: Tone) {
    let t = out.look.tokens();
    let rad = radius(out, Radius::R2);
    let (fg, bg, _) = tone_colors(out, tone);
    let card_bg = if tone == Tone::Quiet {
        t.surface_elevated
    } else {
        bg
    };
    out.skin("panel_inset", rect, |out| {
        out.fill_rounded(rect, rad, card_bg);
        out.frame_rounded(rect, rad, t.border_subtle, 1.0);
    });
    if tone != Tone::Quiet {
        out.fill(Rect::new(rect.x + 2.0, rect.y + 4.0, 3.0, rect.h - 8.0), fg);
    }
    // 值默认占四成多；一边长一边短时，长的一边借用另一边空着的地方。
    let spare = rect.w - 18.0 - text_width_at(label, FONT_CAPTION);
    let want = text_width_at(value, FONT_CAPTION) + 6.0;
    let val_w = (rect.w * 0.44)
        .clamp(38.0, 120.0)
        .min(spare.max(want))
        .max(want.min(spare));
    let lx = rect.x + if tone == Tone::Quiet { 8.0 } else { 9.0 };
    let lw = (rect.w - val_w - 18.0).max(20.0);
    out.styled_text(
        lx,
        rect.y + (rect.h - FONT_CAPTION) * 0.5,
        label,
        FONT_CAPTION,
        FontStyle::Regular,
        Some(lw),
        t.text_secondary,
        Align::Left,
    );
    out.styled_text(
        rect.right() - 8.0,
        rect.y + (rect.h - FONT_CAPTION) * 0.5,
        value,
        FONT_CAPTION,
        FontStyle::MonoNumeric,
        Some(val_w),
        if tone == Tone::Quiet {
            t.text_primary
        } else {
            fg
        },
        Align::Right,
    );
}

/// 绘制物品图标（无 `ItemId` 时退化为圆角代表色块）。
pub(super) fn draw_item_badge(
    out: &mut DrawList,
    rect: Rect,
    item: Option<ItemId>,
    color: [u8; 3],
) {
    let t = out.look.tokens();
    let rad = radius(out, Radius::R1);
    out.fill_rounded(rect, rad, t.surface_recessed);
    out.frame_rounded(rect, rad, t.border_subtle, 1.0);
    if let Some(id) = item {
        out.item(rect.inset(2.0), id, Color::rgb(color_u32(color)));
    } else {
        out.fill_rounded(rect.inset(4.0), rad, Color::rgb(color_u32(color)));
    }
}

fn color_u32([r, g, b]: [u8; 3]) -> u32 {
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

/// 绘制带警示斜纹框的核电紧急停堆防护区背景。
pub(super) fn draw_danger_zone(out: &mut DrawList, rect: Rect, label: &str) {
    let t = out.look.tokens();
    let rad = radius(out, Radius::R2);
    out.fill_rounded(rect, rad, t.func_danger.bg);
    out.frame_rounded(rect, rad, t.func_danger.border, 1.5);
    out.with_clip(rect.inset(1.0), |out| {
        let step = 14.0;
        let stripe_c = t.func_danger.fg.with_alpha(46);
        let mut x = rect.x - rect.h;
        while x < rect.right() + rect.h {
            out.polyline(
                vec![[x, rect.bottom()], [x + rect.h, rect.y]],
                stripe_c,
                3.0,
                false,
            );
            x += step;
        }
    });
    if !label.is_empty() {
        out.styled_text(
            rect.x + 8.0,
            rect.y + 4.0,
            label,
            FONT_MICRO,
            FontStyle::Semibold,
            Some((rect.w - 16.0).max(20.0)),
            t.func_danger.fg,
            Align::Left,
        );
    }
}

/// 包装标准 4 变体按钮绘制。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_action_button(
    out: &mut DrawList,
    rect: Rect,
    label: &str,
    variant: ButtonVariant,
    hover: bool,
    enabled: bool,
    focused: bool,
    breakpoint: Breakpoint,
) {
    draw_button(
        out,
        rect,
        label,
        &ButtonOptions {
            variant,
            state: ButtonState {
                hover,
                enabled,
                focused,
                ..ButtonState::default()
            },
            hover_t: f32::from(hover),
            press_t: 0.0,
            reduced_motion: true,
            breakpoint,
        },
    );
}
