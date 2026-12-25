//! 开局目标与试玩卡片在窗口打开时的隐藏与视口避让回归测试（从 `tests_stage` 拆出）。

use super::stage::{from_layout, to_layout};
use super::tests_stage::empty_info;
use super::theme_bridge::HudPalette;
use egui::{LayerId, Order, Pos2, Rect};
use mw_hudlayout::Layer;
use mw_ui::skin::Look;

#[test]
fn window_open_hides_goal_and_trial_across_viewports() {
    let ctx = egui::Context::default();
    let info = empty_info(Look::Dark);
    let pal = HudPalette::for_look(info.look);
    let mut o = super::Overlay::new(None);
    for (w, h) in [(2560.0, 1600.0), (1280.0, 720.0), (640.0, 360.0)] {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |root| {
            let p = root
                .ctx()
                .layer_painter(LayerId::new(Order::Foreground, "goal-window-open".into()));
            let cross = super::stage::crosshair_rect(screen);
            for is_trial in [false, true] {
                o.trial = is_trial.then(|| ("vehicle", Some("note".into())));
                let ids = if is_trial {
                    ("trial_title", "trial_body")
                } else {
                    ("goal_title", "goal_body")
                };
                o.window_open = false;
                let mut closed = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
                closed.reserve("crosshair", Layer::World, to_layout(cross));
                o.draw_goal(root.ctx(), &p, &mut closed, &pal, &info);
                for id in [ids.0, ids.1] {
                    let r = closed
                        .entries()
                        .iter()
                        .find(|e| e.id == id)
                        .map(|e| from_layout(e.rect))
                        .unwrap_or_else(|| panic!("{w}x{h}: missing {id}"));
                    assert!(screen.contains_rect(r), "{w}x{h}: {id} {r:?} out of bounds");
                    assert!(!r.intersects(cross), "{w}x{h}: {id} overlaps crosshair");
                }
                o.window_open = true;
                let mut opened = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
                o.draw_goal(root.ctx(), &p, &mut opened, &pal, &info);
                assert!(
                    opened.entries().is_empty(),
                    "{w}x{h}: window_open should hide {ids:?}"
                );
            }
        });
    }
}
