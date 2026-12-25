//! 底座主线桌面叠加层回归测试：纯底座 HUD 切换、首次弹窗防重复、致谢页跳转与持久化标记。

use super::stage::{from_layout, to_layout};
use super::tests_stage::empty_info;
use super::theme_bridge::HudPalette;
use super::Overlay;
use egui::{Event, Key as EguiKey, LayerId, Modifiers, Order, Pos2, Rect};
use mw_hudlayout::Layer;
use mw_ui::mainline::MainlineHudView;
use mw_ui::VictoryAction;

#[test]
fn pure_base_replaces_first_line_with_mainline_act_and_shows_boss_bar() {
    let ctx = egui::Context::default();
    let pal = HudPalette::for_look(mw_ui::skin::Look::Dark);
    let mut info = empty_info(mw_ui::skin::Look::Dark);
    info.pure_base = true;
    info.mainline = Some(MainlineHudView {
        act: 4,
        sanctum_hint: String::new(),
        pedestals_lit: 4,
        boss_active: true,
        boss_hp: 150,
        boss_max_hp: 200,
        crystals_alive: 2,
        victory: false,
    });
    let o = Overlay::new(None);
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let raw = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let _ = ctx.run_ui(raw, |root| {
        let p = root
            .ctx()
            .layer_painter(LayerId::new(Order::Foreground, "mainline-test".into()));
        let mut stage = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
        o.draw_goal(root.ctx(), &p, &mut stage, &pal, &info);
        o.draw_mainline_boss(root.ctx(), &mut stage, &info);
        let ids: Vec<&str> = stage.entries().iter().map(|e| e.id).collect();
        assert!(
            ids.contains(&"mainline_act"),
            "missing mainline_act: {ids:?}"
        );
        assert!(
            ids.contains(&"mainline_boss"),
            "missing mainline_boss: {ids:?}"
        );
        assert!(!ids.contains(&"goal_title"), "FirstLine must be replaced");
        let act_r = stage
            .entries()
            .iter()
            .find(|e| e.id == "mainline_act")
            .map(|e| from_layout(e.rect))
            .unwrap();
        let boss_r = stage
            .entries()
            .iter()
            .find(|e| e.id == "mainline_boss")
            .map(|e| from_layout(e.rect))
            .unwrap();
        assert!(screen.contains_rect(act_r) && screen.contains_rect(boss_r));
        assert!(!act_r.intersects(boss_r));
    });
}

#[test]
fn victory_modal_opens_credits_returns_and_persists_continue() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut overlay = Overlay::hosted(dir.path().to_path_buf());
    assert!(!overlay.victory_shown);
    assert!(!overlay.captures());

    let summary = mw_play::MainlineVictorySummary {
        clear_ms: 185_000,
        death_count: 2,
        clear_count: 1,
    };
    overlay.open_mainline_victory((800.0, 600.0), summary);
    assert!(overlay.victory_open());
    assert!(overlay.captures());
    assert!(overlay.focus(false).owned_by("victory"));

    let key = |k: EguiKey| Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    overlay.feed_victory_egui(
        &[key(EguiKey::ArrowLeft), key(EguiKey::Enter)],
        1.0,
        (800.0, 600.0),
    );
    assert_eq!(
        overlay.take_victory_action(),
        Some(VictoryAction::OpenCredits)
    );
    assert!(overlay.victory_in_credits());
    assert!(overlay.victory_open());

    overlay.feed_victory_egui(&[key(EguiKey::Escape)], 2.0, (800.0, 600.0));
    assert_eq!(overlay.take_victory_action(), None);
    assert!(overlay.victory_open() && !overlay.victory_in_credits());

    overlay.feed_victory_egui(&[key(EguiKey::Escape)], 3.0, (800.0, 600.0));
    assert_eq!(
        overlay.take_victory_action(),
        Some(VictoryAction::ContinuePlay)
    );
    assert!(!overlay.victory_open());
    assert!(overlay.victory_shown);

    let reopened = Overlay::hosted(dir.path().to_path_buf());
    assert!(
        reopened.victory_shown,
        "reopened save must remember victory"
    );
    assert_eq!(reopened.focus(false).owned_by("victory"), false);
    let _ = Layer::Hud;
}

#[test]
fn victory_and_credits_buttons_pass_agent_widget_act_without_occlusion() {
    let mut overlay = Overlay::new(None);
    overlay.open_mainline_victory(
        (800.0, 600.0),
        mw_play::MainlineVictorySummary {
            clear_ms: 90_000,
            death_count: 1,
            clear_count: 1,
        },
    );
    let mut list = mw_ui::DrawList::default();
    list.set_collect_semantics(true);
    overlay.mainline_victory.borrow().draw(&mut list, false);
    let elems = crate::agent::ui_scan::scan_mw_ui(&list, 1.0);
    for id in [
        "victory_credits",
        "victory_continue",
        "victory_return_title",
    ] {
        let req = serde_json::json!({"target_id": id, "kind": "click"});
        let (_, pt) = crate::agent::actuate::resolve_widget_action(&elems, &req)
            .unwrap_or_else(|e| panic!("{id} should be clickable: {e}"));
        assert!(pt[0] > 0.0 && pt[1] > 0.0);
    }

    overlay.open_mainline_credits((800.0, 600.0));
    let mut credits_list = mw_ui::DrawList::default();
    credits_list.set_collect_semantics(true);
    overlay
        .mainline_victory
        .borrow()
        .draw(&mut credits_list, false);
    let credits_elems = crate::agent::ui_scan::scan_mw_ui(&credits_list, 1.0);
    for id in [
        "credits_tab_credits",
        "credits_tab_licenses",
        "credits_back",
    ] {
        let req = serde_json::json!({"target_id": id, "kind": "click"});
        crate::agent::actuate::resolve_widget_action(&credits_elems, &req)
            .unwrap_or_else(|e| panic!("{id} should be clickable: {e}"));
    }
}
