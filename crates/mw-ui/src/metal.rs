//! 存储网络窗口共用的精密工控小部件：冷钢面板、读数铭牌、侧栏图标按钮、标准按钮映射、
//! 阈值进度条、统一滚动条与数量缩写。
//!
//! 统一收敛至 [`crate::tokens::ThemeTokens`]，贯通暗色「暮锻」、浅色「瓷昼」与经典三档外观；
//! 全部绘制函数严格零发声，不引入库网或图形后端依赖。

mod controls;
mod format;
mod panel;

pub use controls::{
    metal_button, metal_button_state, metal_button_variant, scrollbar, side_button,
    side_icon_button,
};
pub use format::{grouped, short_count};
pub(crate) use panel::slot_radius;
pub use panel::{metal_badge, metal_bar, metal_panel, metal_vbar, plate, threshold_color, well};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{DrawCmd, DrawList, Rect};
    use crate::skin::Look;
    use crate::theme::{STEEL, STEEL_DARK, STEEL_LIGHT, WELL};

    #[test]
    fn counts_are_abbreviated_and_grouped() {
        assert_eq!(short_count(999), "999");
        assert_eq!(short_count(1_000), "1K");
        assert_eq!(short_count(1_500), "1.5K");
        assert_eq!(short_count(44_000), "44K");
        assert_eq!(short_count(250_000), "250K");
        assert_eq!(short_count(500_000_000_000), "500G");
        assert_eq!(short_count(2_500_000_000_000), "2.5T");
        assert_eq!(short_count(3_400_000), "3.4M");
        assert_eq!(grouped(1_005), "1,005");
        assert_eq!(grouped(16_000), "16,000");
        assert_eq!(grouped(12), "12");
    }

    #[test]
    fn metal_widgets_use_theme_tokens_across_all_looks() {
        for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
            let tokens = look.tokens();
            let mut out = DrawList {
                look,
                ..Default::default()
            };
            let panel = Rect::new(0.0, 0.0, 220.0, 120.0);
            let r = Rect::new(8.0, 30.0, 120.0, 24.0);
            metal_panel(&mut out, panel, "终端");
            plate(&mut out, r, "状态");
            well(&mut out, Rect::new(8.0, 60.0, 36.0, 36.0), true);
            metal_button(&mut out, r, "确定", true, true);
            let before_scroll = out.cmds.len();
            scrollbar(&mut out, Rect::new(200.0, 30.0, 8.0, 60.0), 0, 20, 5);
            assert!(out.cmds.iter().any(|c| matches!(
                c,
                DrawCmd::FillRounded { color, .. } if *color == tokens.surface_console
            )));
            assert!(out.cmds.iter().any(|c| matches!(
                c,
                DrawCmd::FillRounded { color, .. } if *color == tokens.surface_recessed
            )));
            assert!(out.cmds.iter().all(|c| match c {
                DrawCmd::Fill { color, .. } | DrawCmd::FillRounded { color, .. } => {
                    *color != STEEL
                        && *color != STEEL_DARK
                        && *color != STEEL_LIGHT
                        && *color != WELL
                }
                _ => true,
            }));
            // 确认不再绘制旧版 3×3 角铆钉。
            assert!(!out.cmds.iter().any(|c| matches!(
                c,
                DrawCmd::Fill { rect, .. }
                    if (rect.w - 3.0).abs() < 0.01 && (rect.h - 3.0).abs() < 0.01
            )));
            assert!(out.cmds[before_scroll..].iter().all(|c| match c {
                DrawCmd::Fill { rect, .. } => rect.h <= 60.0 && rect.w >= 0.0,
                _ => true,
            }));
        }
    }

    #[test]
    fn threshold_color_switches_at_amber_and_danger() {
        let t = Look::Dark.tokens();
        assert_eq!(
            threshold_color(t, 0.5, 0.85, 0.95, t.func_vault.fg),
            t.func_vault.fg
        );
        assert_eq!(
            threshold_color(t, 0.88, 0.85, 0.95, t.func_vault.fg),
            t.func_power.fg
        );
        assert_eq!(
            threshold_color(t, 0.96, 0.85, 0.95, t.func_vault.fg),
            t.func_danger.fg
        );
        assert_eq!(
            threshold_color(t, f32::NAN, 0.85, 0.95, t.func_vault.fg),
            t.func_vault.fg
        );
    }

    #[test]
    fn narrow_metal_panel_never_emits_negative_width() {
        let mut out = DrawList::default();
        metal_panel(&mut out, Rect::new(0.0, 0.0, 60.0, 40.0), "窄");
        assert!(out.cmds.iter().all(|c| match c {
            DrawCmd::Fill { rect, .. }
            | DrawCmd::Frame { rect, .. }
            | DrawCmd::FillRounded { rect, .. }
            | DrawCmd::FrameRounded { rect, .. } => rect.w >= 0.0 && rect.h >= 0.0,
            _ => true,
        }));
    }
}
