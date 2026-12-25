//! 农牧生态桌面叠加层回归测试：HUD 布局、三套外观、幂等弹窗与 `ContinuePlay` 持久化。

use super::bio::bio_hud_view;
use super::stage::to_layout;
use super::tests_stage::empty_info;
use super::Overlay;
use egui::{Event, Key as EguiKey, Modifiers, Pos2, Rect};
use mw_play::bio_hud::{BioHudState, BioProgressInput};
use mw_ui::skin::Look;
use mw_ui::VictoryAction;

fn completed_state() -> BioHudState {
    let mut st = BioHudState::default();
    st.apply_snapshot(BioProgressInput {
        best_trait_sum: 9,
        greenhouse_tier: 3,
        active_greenhouse_slots: 1,
        greenhouse_has_supply: true,
        functional_bee_count: 1,
        bank_key_loci_covered: 4,
        bank_key_loci_total: 4,
        distinct_dishes_cooked: 4,
        distinct_later_dishes_cooked: 1,
        variety_tier: 2,
        nutrients_balanced: true,
        latched: None,
        settled: true,
        settled_at_ms: Some(95_000),
    });
    st
}

#[test]
fn bio_hud_card_places_cleanly_in_all_looks() {
    let st = completed_state();
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let o = Overlay::new(None);
    for look in [Look::Dark, Look::Light, Look::Classic] {
        let mut info = empty_info(look);
        info.bio = bio_hud_view(&st, false);
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |root| {
            let mut stage = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
            o.draw_bio_hud(root.ctx(), &mut stage, &info);
            assert!(
                stage.entries().iter().any(|e| e.id == "bio_hud"),
                "missing bio_hud stage entry"
            );
        });
    }
}

#[test]
fn bio_victory_popup_is_idempotent_and_persists_continue() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut overlay = Overlay::hosted(dir.path().to_path_buf());
    let mut state = completed_state();
    assert!(overlay.sync_bio_victory(&mut state, (800.0, 600.0)));
    assert!(overlay.bio_victory_open());
    assert!(overlay.captures());
    assert!(overlay.focus(false).owned_by("victory"));

    // 同一帧或后续帧重复同步不得再次触发弹窗。
    assert!(!overlay.sync_bio_victory(&mut state, (800.0, 600.0)));

    let esc = Event::Key {
        key: EguiKey::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    overlay.feed_bio_victory_egui(&[esc], 1.0, (800.0, 600.0));
    assert_eq!(
        overlay.take_bio_victory_action(),
        Some(VictoryAction::ContinuePlay)
    );
    assert!(!overlay.bio_victory_open());
    assert!(overlay.bio_victory_shown);

    let mut reopened = Overlay::hosted(dir.path().to_path_buf());
    assert!(reopened.bio_victory_shown);
    let mut fresh_state = completed_state();
    assert!(!reopened.sync_bio_victory(&mut fresh_state, (800.0, 600.0)));
    assert!(!reopened.bio_victory_open());
}
