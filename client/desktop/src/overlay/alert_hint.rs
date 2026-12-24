//! 开发者/调试器启用时的游戏内一行自动报警提示（无异常或未开调试时零绘制）。

use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, HudPalette};
use super::Overlay;
use egui::{Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Shift, Stage};

fn paint_line(p: &Painter, stage: &mut Stage, pal: &HudPalette, text: &str, level: u8) -> Rect {
    let screen = from_layout(stage.screen());
    let color = match level {
        3 => pal.danger,
        2 => pal.accent,
        _ => pal.power,
    };
    let max_w = (screen.width() - 24.0).max(120.0);
    let galley = p.layout(text.to_owned(), mono_font(11.5), color, max_w - 16.0);
    let w = (galley.size().x + 16.0).min(max_w);
    let h = (galley.size().y + 6.0).min((screen.height() - 16.0).max(20.0));
    let top_y = screen.top() + 12.0;
    let want = Rect::from_min_size(
        Pos2::new(screen.center().x - w * 0.5, top_y),
        egui::vec2(w, h),
    );
    let placed = from_layout(stage.place("alert_hint", Layer::Info, to_layout(want), Shift::Down));
    paint_hud_panel(p, placed, pal, pal.r1, Some(color));
    p.galley(
        Pos2::new(placed.left() + 8.0, placed.top() + 3.0),
        galley,
        color,
    );
    placed
}

impl Overlay {
    /// 开发者工具启用且存在自动报警时，在屏幕上绘制一行紧凑提示。
    pub(super) fn draw_alert_hint(&self, p: &Painter, stage: &mut Stage, pal: &HudPalette) {
        let Some((text, level)) = crate::probe::alert_line() else {
            return;
        };
        paint_line(p, stage, pal, &text, level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui::skin::Look;

    #[test]
    fn alert_hint_stays_in_bounds_on_all_viewports() {
        let ctx = egui::Context::default();
        let pal = HudPalette::for_look(Look::Dark);
        for (w, h) in [
            (1280.0, 800.0),
            (960.0, 540.0),
            (844.0, 390.0),
            (640.0, 360.0),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run_ui(raw, |ui| {
                let mut stage = Stage::new(to_layout(screen), 6.0);
                let r = paint_line(
                    ui.painter(),
                    &mut stage,
                    &pal,
                    "调试报警：掉帧（帧耗时 p99 48.0ms） · F9 查看",
                    2,
                );
                assert!(r.left() >= screen.left() - 0.5);
                assert!(r.right() <= screen.right() + 0.5);
                assert!(r.top() >= screen.top() - 0.5);
                assert!(r.bottom() <= screen.bottom() + 0.5);
            });
        }
    }
}
