//! 独立引擎调试器「暮锻曜仪」暗色「暮锻」色板本地常量镜像。
//!
//! 严守 `tools/package_rules.py` 零反向依赖红线：本模块仅使用 `egui::Color32`，
//! 不引入 `mw-ui`、`mw-uipaint` 或任何玩法包，色值与 `docs/design/art/ui-design-system.md` 对齐。

use egui::{Color32, CornerRadius, Stroke, Visuals};

/// 深层背景板岩色（`#141C22`）。
pub const BG_DEEP: Color32 = Color32::from_rgb(0x14, 0x1C, 0x22);
/// 主面板底色 `surface.base`（`#172027`）。
pub const SURFACE_BASE: Color32 = Color32::from_rgb(0x17, 0x20, 0x27);
/// 工控底色 `surface.console`（`#1C232A`）。
pub const SURFACE_CONSOLE: Color32 = Color32::from_rgb(0x1C, 0x23, 0x2A);
/// 浮起控件底色 `surface.elevated`（`#232F39`）。
pub const SURFACE_ELEVATED: Color32 = Color32::from_rgb(0x23, 0x2F, 0x39);
/// 内凹槽与图表画布底色 `surface.recessed`（`#10171D`）。
pub const SURFACE_RECESSED: Color32 = Color32::from_rgb(0x10, 0x17, 0x1D);

/// 内部分隔线 `border.subtle`（`#26333D`）。
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x26, 0x33, 0x3D);
/// 外框基准暗描边 `border.default`（`#0E1418`）。
pub const BORDER_DEFAULT: Color32 = Color32::from_rgb(0x0E, 0x14, 0x18);
/// 焦点环与激活边框 `border.focus`（`#E48B3C`）。
pub const BORDER_FOCUS: Color32 = Color32::from_rgb(0xE4, 0x8B, 0x3C);

/// 主文字 `text.primary`（`#ECE7DC`）。
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xEC, 0xE7, 0xDC);
/// 次级说明与表头 `text.secondary`（`#94A3AD`）。
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x94, 0xA3, 0xAD);
/// 禁用与弱占位 `text.disabled`（`#5B6973`）。
pub const TEXT_DISABLED: Color32 = Color32::from_rgb(0x5B, 0x69, 0x73);
/// 暖铜实底反色文字 `text.on_accent`（`#172027`）。
pub const TEXT_ON_ACCENT: Color32 = Color32::from_rgb(0x17, 0x20, 0x27);

/// 暖琥珀铜主强调 `accent.primary`（`#E48B3C`）。
pub const ACCENT: Color32 = Color32::from_rgb(0xE4, 0x8B, 0x3C);
/// 强调次级衬底 `accent.dim`（`#8C5120`）。
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x8C, 0x51, 0x20);

/// 电力/慢帧预警 `func.power`（`#E8B93C`）。
pub const POWER: Color32 = Color32::from_rgb(0xE8, 0xB9, 0x3C);
/// 正常/变快/物流 `func.logistics`（`#5AC278`）。
pub const LOGISTICS: Color32 = Color32::from_rgb(0x5A, 0xC2, 0x78);
/// 流体/数值曲线 `func.fluid`（`#4AA3E8`）。
pub const FLUID: Color32 = Color32::from_rgb(0x4A, 0xA3, 0xE8);
/// 加工/科研/探测 `func.process`（`#35D2E0`）。
pub const PROCESS: Color32 = Color32::from_rgb(0x35, 0xD2, 0xE0);
/// 告警/卡顿/差异 `func.danger`（`#F06A6A`）。
pub const DANGER: Color32 = Color32::from_rgb(0xF0, 0x6A, 0x6A);

/// 选中帧高亮带（半透明暖铜，预乘 alpha）。
pub const FRAME_BAND: Color32 = Color32::from_rgba_premultiplied(23, 14, 6, 26);
/// 网格刻度与参考线（低透明冷灰，预乘 alpha）。
pub const GRID_LINE: Color32 = Color32::from_rgba_premultiplied(21, 23, 24, 36);
/// 阈值横线与游标竖线（半透明象牙白，预乘 alpha）。
pub const GUIDE_LINE: Color32 = Color32::from_rgba_premultiplied(72, 71, 67, 78);

/// 构造「暮锻曜仪」暗色 `egui::Visuals`。
pub fn visuals() -> Visuals {
    let mut v = Visuals::dark();
    let r_win = CornerRadius::same(6);
    let r_ctrl = CornerRadius::same(4);

    v.panel_fill = SURFACE_BASE;
    v.window_fill = SURFACE_BASE;
    v.window_stroke = Stroke::new(1.0, BORDER_DEFAULT);
    v.window_corner_radius = r_win;
    v.faint_bg_color = SURFACE_CONSOLE;
    v.extreme_bg_color = SURFACE_RECESSED;
    v.override_text_color = Some(TEXT_PRIMARY);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = POWER;
    v.error_fg_color = DANGER;
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(1.0, BORDER_FOCUS);

    v.widgets.noninteractive.bg_fill = SURFACE_BASE;
    v.widgets.noninteractive.weak_bg_fill = BG_DEEP;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    v.widgets.noninteractive.corner_radius = r_ctrl;

    v.widgets.inactive.bg_fill = SURFACE_ELEVATED;
    v.widgets.inactive.weak_bg_fill = SURFACE_CONSOLE;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
    v.widgets.inactive.corner_radius = r_ctrl;

    v.widgets.hovered.bg_fill = SURFACE_ELEVATED;
    v.widgets.hovered.weak_bg_fill = SURFACE_ELEVATED;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT_PRIMARY);
    v.widgets.hovered.corner_radius = r_ctrl;

    v.widgets.active.bg_fill = ACCENT_DIM;
    v.widgets.active.weak_bg_fill = ACCENT_DIM;
    v.widgets.active.bg_stroke = Stroke::new(1.5, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.5, TEXT_PRIMARY);
    v.widgets.active.corner_radius = r_ctrl;

    v.widgets.open.bg_fill = SURFACE_ELEVATED;
    v.widgets.open.weak_bg_fill = SURFACE_ELEVATED;
    v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
    v.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    v.widgets.open.corner_radius = r_ctrl;

    v
}

/// 将「暮锻曜仪」暗色主题应用到调试器 `egui::Context`。
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals(visuals());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel_lum(c: Color32) -> f64 {
        let ch = [c.r(), c.g(), c.b()].map(|v| f64::from(v) / 255.0);
        let lin = ch.map(|v| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (la, lb) = (rel_lum(a), rel_lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn inspector_theme_mirrors_twilight_forge_and_passes_wcag() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let v = ctx.global_style().visuals.clone();
        assert!(v.dark_mode);
        assert_eq!(v.panel_fill, SURFACE_BASE);
        assert_eq!(v.faint_bg_color, SURFACE_CONSOLE);
        assert_eq!(v.extreme_bg_color, SURFACE_RECESSED);
        assert_eq!(v.hyperlink_color, ACCENT);
        assert_ne!(v.panel_fill, Color32::BLACK);
        assert_ne!(v.panel_fill, Color32::WHITE);

        for bg in [SURFACE_BASE, SURFACE_CONSOLE, SURFACE_ELEVATED] {
            for fg in [
                TEXT_PRIMARY,
                TEXT_SECONDARY,
                ACCENT,
                POWER,
                LOGISTICS,
                FLUID,
                PROCESS,
                DANGER,
            ] {
                assert!(
                    contrast(fg, bg) >= 4.5,
                    "contrast too low: {fg:?} vs {bg:?}"
                );
            }
        }
    }
}
