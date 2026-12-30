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

fn painted_text(shapes: &[egui::epaint::ClippedShape]) -> String {
    let mut out = String::new();
    for clipped in shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            out.push_str(&text.galley.job.text);
            out.push('\n');
        }
    }
    out
}

#[test]
fn quest_goal_replaces_first_line_across_viewports_and_respects_flags() {
    let ctx = egui::Context::default();
    let mut info = empty_info(Look::Dark);
    info.quest_goal = Some(mw_ui::QuestGoalView {
        title: "立足 0/9".into(),
        body: "工作台\n合成 工作台 0/1".into(),
        tracked: false,
    });
    let pal = HudPalette::for_look(info.look);
    let mut o = super::Overlay::new(None);
    assert!(o.shows_quest_goal(&info));

    for (w, h) in [(2560.0, 1600.0), (1280.0, 720.0), (640.0, 360.0)] {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |root| {
            let p = root
                .ctx()
                .layer_painter(LayerId::new(Order::Foreground, "quest-goal".into()));
            let cross = super::stage::crosshair_rect(screen);
            let mut stage = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
            stage.reserve("crosshair", Layer::World, to_layout(cross));
            o.draw_goal(root.ctx(), &p, &mut stage, &pal, &info);
            for id in ["goal_title", "goal_body"] {
                let r = stage
                    .entries()
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| from_layout(e.rect))
                    .unwrap_or_else(|| panic!("{w}x{h}: missing {id}"));
                assert!(screen.contains_rect(r), "{w}x{h}: {id} {r:?} out of bounds");
                assert!(!r.intersects(cross), "{w}x{h}: {id} overlaps crosshair");
            }
        });
        let text = painted_text(&out.shapes);
        assert!(text.contains("立足 0/9"), "{w}x{h}: {text}");
        assert!(text.contains("工作台"), "{w}x{h}: {text}");
        assert!(!text.contains("开局目标"), "{w}x{h}: {text}");
    }

    // 创造、调试、开窗、纯底座、试玩场景与 quests_only 空状态都不会误画旧开局目标。
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let raw = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let mut creative = empty_info(Look::Dark);
    creative.creative = true;
    creative.quest_goal = info.quest_goal.clone();
    assert!(!o.shows_quest_goal(&creative));

    let mut pure_base = empty_info(Look::Dark);
    pure_base.pure_base = true;
    pure_base.quest_goal = info.quest_goal.clone();
    assert!(!o.shows_quest_goal(&pure_base));

    o.debug = true;
    assert!(!o.shows_quest_goal(&info));
    o.debug = false;
    o.window_open = true;
    assert!(!o.shows_quest_goal(&info));
    o.window_open = false;
    o.trial = Some(("vehicle", None));
    assert!(!o.shows_quest_goal(&info));
    o.trial = None;

    o.quests_only = true;
    let empty = empty_info(Look::Dark);
    let _ = ctx.run_ui(raw, |root| {
        let p = root
            .ctx()
            .layer_painter(LayerId::new(Order::Foreground, "quest-empty".into()));
        let mut stage = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
        o.draw_goal(root.ctx(), &p, &mut stage, &pal, &empty);
        assert!(stage.entries().is_empty());
        o.draw_goal(root.ctx(), &p, &mut stage, &pal, &creative);
        assert!(stage.entries().is_empty());
        o.debug = true;
        o.draw_goal(root.ctx(), &p, &mut stage, &pal, &info);
        assert!(stage.entries().is_empty());
    });
}
