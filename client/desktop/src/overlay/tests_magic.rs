//! 魔法玩法包桌面叠加层单元测试：四态 HUD 避让、失稳预警与通关结算幂等持久化。

use super::magic::hud_view;
use super::stage::{from_layout, to_layout};
use super::tests_stage::empty_info;
use super::Overlay;
use egui::{Event, Key as EguiKey, Modifiers, Pos2, Rect};
use mw_play::{MagicHudState, MagicVictorySummary, MagicWarpSeverity};
use mw_ui::magic_hud::{MagicHudView, MagicWarpAlert};
use mw_ui::VictoryAction;

#[test]
fn magic_hud_and_banner_avoid_existing_stage_entries() {
    let ctx = egui::Context::default();
    let mut info = empty_info(mw_ui::skin::Look::Dark);
    info.magic = Some(MagicHudView {
        field_pct: 15,
        warp_counter: 42,
        warp_alert: MagicWarpAlert::Stop,
        ..MagicHudView::default()
    });
    let o = Overlay::new(None);
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let raw = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let _ = ctx.run_ui(raw, |root| {
        let mut stage = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
        stage.reserve(
            "fps",
            mw_hudlayout::Layer::Hud,
            to_layout(Rect::from_min_size(
                Pos2::new(12.0, 12.0),
                egui::vec2(90.0, 22.0),
            )),
        );
        stage.reserve(
            "mainline_boss",
            mw_hudlayout::Layer::Info,
            to_layout(Rect::from_min_size(
                Pos2::new(470.0, 10.0),
                egui::vec2(340.0, 48.0),
            )),
        );
        o.draw_magic_hud(root.ctx(), &mut stage, &info);
        o.draw_magic_warp_banner(root.ctx(), &mut stage, &info);
        let hud_r = stage
            .entries()
            .iter()
            .find(|e| e.id == "magic_hud")
            .map(|e| from_layout(e.rect))
            .expect("magic_hud placed");
        let banner_r = stage
            .entries()
            .iter()
            .find(|e| e.id == "magic_warp_banner")
            .map(|e| from_layout(e.rect))
            .expect("magic_warp_banner placed");
        let boss_r = stage
            .entries()
            .iter()
            .find(|e| e.id == "mainline_boss")
            .map(|e| from_layout(e.rect))
            .expect("mainline_boss");
        assert!(screen.contains_rect(hud_r) && screen.contains_rect(banner_r));
        assert!(!banner_r.intersects(boss_r));
        assert!(!hud_r.intersects(banner_r));
    });
}

#[test]
fn magic_hud_view_maps_play_state_cleanly() {
    let mut state = MagicHudState::default();
    assert!(hud_view(&state, false).is_none());
    state.apply_field_pct(20);
    state.warp_counter = 25;
    state.warp_severity = MagicWarpSeverity::Warn;
    let view = hud_view(&state, true).expect("active view");
    assert!(view.collapsed);
    assert!(view.field_low());
    assert_eq!(view.warp_alert, MagicWarpAlert::Warn);
}

#[test]
fn magic_victory_modal_fires_once_and_persists_dismiss() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut overlay = Overlay::hosted(dir.path().to_path_buf());
    assert!(!overlay.magic_victory_shown);
    assert!(!overlay.magic_victory_open());

    let mut state = MagicHudState {
        synced: true,
        victory_settled: true,
        victory_settled_at_ms: Some(120_000),
        victory_completed: 5,
        victory_total: 5,
        research_done: 7,
        research_total: 7,
        milestones_done: 7,
        milestones_total: 7,
        ..MagicHudState::default()
    };
    assert!(overlay.sync_magic_victory(&mut state, (800.0, 600.0)));
    assert!(overlay.magic_victory_open());
    assert!(overlay.captures());
    assert!(overlay.focus(false).owned_by("magic_victory"));
    assert!(!overlay.sync_magic_victory(&mut state, (800.0, 600.0)));

    let key = |k: EguiKey| Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    overlay.feed_magic_victory_egui(&[key(EguiKey::Escape)], 1.0, (800.0, 600.0));
    assert_eq!(
        overlay.take_magic_victory_action(),
        Some(VictoryAction::ContinuePlay)
    );
    assert!(!overlay.magic_victory_open());
    assert!(overlay.magic_victory_shown);

    let reopened = Overlay::hosted(dir.path().to_path_buf());
    assert!(reopened.magic_victory_shown);
    let mut fresh_state = MagicHudState {
        synced: true,
        victory_settled: true,
        ..MagicHudState::default()
    };
    let mut reopened = reopened;
    assert!(!reopened.sync_magic_victory(&mut fresh_state, (800.0, 600.0)));

    // ReturnTitle 同样关闭且不重复弹出。
    let mut overlay2 = Overlay::new(None);
    overlay2.open_magic_victory(
        (800.0, 600.0),
        MagicVictorySummary {
            settled_at_ms: 60_000,
            completed_count: 5,
            total_count: 5,
            research_done: 7,
            research_total: 7,
            milestones_done: 7,
            milestones_total: 7,
        },
    );
    overlay2.feed_magic_victory_egui(
        &[key(EguiKey::ArrowRight), key(EguiKey::Enter)],
        2.0,
        (800.0, 600.0),
    );
    assert_eq!(
        overlay2.take_magic_victory_action(),
        Some(VictoryAction::ReturnTitle)
    );
    assert!(!overlay2.magic_victory_open());
    assert!(overlay2.magic_victory_shown);
}
