//! 标题页「暮锻」定制图形徽标、磨砂导览栏几何与右下角构筑/后端信息徽章。

use crate::draw::{Align, DrawList, FontStyle, GradientDir, Rect, Shadow};
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_DISPLAY, FONT_MICRO, FONT_TITLE};

/// 计算标题主菜单磨砂导览栏的矩形区域（`Standard`/`Wide` 靠左 32%，`Compact` 居中紧凑栏）。
pub(super) fn rail_rect(size: (f32, f32)) -> Rect {
    let bp = Breakpoint::from_size(size.0, size.1);
    if bp == Breakpoint::Compact {
        let w = (size.0 - 24.0).clamp(240.0, 360.0).min(size.0.max(120.0));
        let h = (size.1 - 16.0).max(200.0).min(size.1.max(120.0));
        Rect::new(
            ((size.0 - w) * 0.5).floor().max(0.0),
            ((size.1 - h) * 0.5).floor().max(0.0),
            w,
            h,
        )
    } else {
        let w = (size.0 * 0.32).clamp(300.0, 380.0).min(size.0 * 0.45);
        Rect::new(0.0, 0.0, w.floor(), size.1)
    }
}

/// 绘制半透明磨砂板岩导览栏（纯 `egui::Mesh` 原语：垂直微渐变 + 左上/右沿受光高光）。
pub(super) fn draw_frosted_rail(out: &mut DrawList, size: (f32, f32), rail: Rect) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let bp = Breakpoint::from_size(size.0, size.1);
    if bp == Breakpoint::Compact {
        out.fill(Rect::new(0.0, 0.0, size.0, size.1), tokens.bg_scrim);
        let rad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        out.skin("panel_menu", rail, |out| {
            out.fill_rounded(rail, rad, tokens.surface_base.with_alpha(228));
            if !classic {
                out.highlight_edge(rail, rad, tokens.border_highlight);
            }
            out.frame_rounded(rail, rad, tokens.border_default, 1.5);
        });
        return;
    }

    // 宽屏/标准屏：轻微暗角释放右侧 65% 3D 巡航画幅，左侧绘制通透磨砂导览栏。
    out.gradient(
        Rect::new(0.0, 0.0, (rail.w * 1.45).min(size.0), size.1),
        Radius::R0.corners(),
        GradientDir::Horizontal,
        tokens.bg_scrim.with_alpha(150),
        tokens.bg_scrim.with_alpha(0),
    );
    if out.look == Look::Glass {
        let rad = Radius::R3.corners();
        out.skin("panel_menu", rail, |out| {
            out.shadow(rail, Shadow::floating(rad));
            out.fill_rounded(rail, rad, tokens.surface_base.with_alpha(206));
            out.highlight_edge(rail, rad, tokens.border_highlight);
            out.frame_rounded(rail, rad, tokens.border_highlight.with_alpha(26), 1.0);
        });
        return;
    }
    let top_c = tokens.surface_base.with_alpha(216);
    let bot_c = tokens.surface_hud.with_alpha(206);
    out.skin("panel_menu", rail, |out| {
        out.gradient(
            rail,
            Radius::R0.corners(),
            GradientDir::Vertical,
            top_c,
            bot_c,
        );
        // 右沿 1px 亮边与外框暗线勾勒精密玻璃质感。
        out.fill(
            Rect::new(rail.right() - 1.0, rail.y, 1.0, rail.h),
            tokens.border_highlight,
        );
        out.fill(
            Rect::new(rail.right(), rail.y, 1.0, rail.h),
            tokens.border_default.with_alpha(180),
        );
    });
}

/// 绘制「暮锻」风格矢量徽标与标题副标，返回徽标区底部 Y 坐标。
pub(super) fn draw_hero_emblem(out: &mut DrawList, rail: Rect, compact: bool) -> f32 {
    let tokens = out.look.tokens();
    let pad_x = if compact { 16.0 } else { 28.0 };
    let top_y = if compact {
        rail.y + 14.0
    } else {
        rail.y + (rail.h * 0.11).clamp(32.0, 96.0)
    };
    let badge_s = if compact { 32.0 } else { 44.0 };
    let emblem = Rect::new(rail.x + pad_x, top_y, badge_s, badge_s);
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };

    // 徽标底板：优先渲染像素风图腾 `title_emblem`，无贴图时回落冷板岩+暖铜矢量棱线。
    out.skin("title_emblem", emblem, |out| {
        out.gradient(
            emblem,
            rad,
            GradientDir::Vertical,
            tokens.surface_elevated,
            tokens.surface_recessed,
        );
        out.frame_rounded(emblem, rad, tokens.accent_primary.fg, 1.5);
        if out.look != Look::Classic {
            out.highlight_edge(emblem, rad, tokens.border_highlight);
        }
        let cx = emblem.x + emblem.w * 0.5;
        let cy = emblem.y + emblem.h * 0.5;
        let r = emblem.w * 0.30;
        // 内部精密锻造菱形棱线 + 暖铜光弧。
        out.polyline(
            vec![[cx, cy - r], [cx + r, cy], [cx, cy + r], [cx - r, cy]],
            tokens.accent_primary.fg,
            2.0,
            true,
        );
        out.arc(
            [cx, cy],
            r * 0.52,
            -std::f32::consts::FRAC_PI_4,
            std::f32::consts::PI,
            tokens.func_power.fg,
            1.8,
        );
    });

    let title_x = emblem.right() + 12.0;
    let title_size = if compact { 24.0 } else { FONT_DISPLAY };
    let max_tw = (rail.right() - pad_x - title_x).max(60.0);
    out.styled_text(
        title_x,
        top_y - 2.0,
        "mw-game",
        title_size,
        FontStyle::Semibold,
        Some(max_tw),
        tokens.text_primary,
        Align::Left,
    );
    let sub = crate::i18n::tr("ui.title.subtitle");
    let sub_size = if compact { FONT_CAPTION } else { FONT_TITLE };
    out.styled_text(
        title_x,
        top_y + title_size + 2.0,
        sub,
        sub_size,
        FontStyle::Regular,
        Some(max_tw),
        tokens.text_secondary,
        Align::Left,
    );
    let sep_y = (emblem.bottom() + if compact { 8.0 } else { 18.0 }).floor();
    out.gradient(
        Rect::new(rail.x + pad_x, sep_y, (rail.w - 2.0 * pad_x).max(40.0), 2.0),
        Radius::R0.corners(),
        GradientDir::Horizontal,
        tokens.accent_primary.fg,
        tokens.accent_primary.fg.with_alpha(0),
    );
    sep_y + if compact { 10.0 } else { 20.0 }
}

/// 在右下角绘制精简版本与图形后端标识（`MonoNumeric`）。
pub(super) fn draw_build_badge(out: &mut DrawList, size: (f32, f32), info: &str) {
    if info.is_empty() || size.0 < 480.0 {
        return;
    }
    let tokens = out.look.tokens();
    let w = (crate::widgets::text_width_at(info, FONT_MICRO) + 18.0).min(size.0 * 0.45);
    let h = 20.0;
    let r = Rect::new(size.0 - w - 12.0, size.1 - h - 10.0, w, h);
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R4.corners()
    };
    out.skin("panel_hud", r, |out| {
        out.fill_rounded(r, rad, tokens.surface_hud);
        out.frame_rounded(r, rad, tokens.border_subtle, 1.0);
    });
    out.styled_text(
        r.x + r.w * 0.5,
        r.y + (r.h - FONT_MICRO) * 0.5,
        info,
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some((r.w - 10.0).max(20.0)),
        tokens.text_secondary,
        Align::Center,
    );
    crate::draw::hint_label(out, r, info);
}
