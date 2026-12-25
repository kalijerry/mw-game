//! 废城探险桌面叠加层回归测试：任务追踪卡/返回报告防撞、收起状态持久化、通关结算幂等与语义树。

use super::stage::{from_layout, to_layout};
use super::tests_stage::empty_info;
use super::Overlay;
use egui::{Event, Key as EguiKey, Modifiers, Pos2, Rect};
use mw_ui::expedition::{
    ExpeditionHudView, ExpeditionOrderRow, ExpeditionOrderView, ExpeditionPowerPriority,
    ExpeditionReturnReportView, ExpeditionStopReason, EXPEDITION_TRACK_ID,
};
use mw_ui::{VictoryAction, VictoryTrack};

fn sample_hud_view(stop: ExpeditionStopReason, victory: bool) -> ExpeditionHudView {
    ExpeditionHudView {
        lighting: ExpeditionOrderView {
            title_key: "ui.expedition.order.lighting",
            complete: victory,
            rows: vec![ExpeditionOrderRow {
                item: "gear".into(),
                delivered: if victory { 3 } else { 1 },
                total: 3,
            }],
        },
        drainage: ExpeditionOrderView {
            title_key: "ui.expedition.order.drainage",
            complete: victory,
            rows: Vec::new(),
        },
        lift: ExpeditionOrderView {
            title_key: "ui.expedition.order.lift",
            complete: victory,
            rows: vec![ExpeditionOrderRow {
                item: "circuit".into(),
                delivered: if victory { 1 } else { 0 },
                total: 1,
            }],
        },
        grid_powered: !matches!(stop, ExpeditionStopReason::NoPower),
        priority: ExpeditionPowerPriority::PumpFirst,
        pump_shortfall_w: 0,
        lift_shortfall_w: if matches!(stop, ExpeditionStopReason::PowerShortage) {
            10
        } else {
            0
        },
        water_ml: if victory { 300_000 } else { 900_000 },
        dry_ml: 300_000,
        pumped_ml: if victory { 900_000 } else { 300_000 },
        usable_filters: 2,
        in_transit_filters: 1,
        filter_gap: 3,
        stable_service_cycles: if victory { 3 } else { 1 },
        required_service_cycles: 3,
        current_stop: stop,
        report: Some(ExpeditionReturnReportView {
            from_ms: 0,
            to_ms: 120_000,
            longest_stop: stop,
            longest_stop_ms: 25_000,
            delivered_total: 6,
            in_transit: 1,
            shortfall: 3,
        }),
        victory_achieved: victory,
        achieved_at_ms: victory.then_some(180_000),
        collapsed: false,
    }
}

#[test]
fn tracker_and_return_report_stay_in_bounds_and_disjoint() {
    let ctx = egui::Context::default();
    let mut info = empty_info(mw_ui::skin::Look::Dark);
    info.expedition = Some(sample_hud_view(ExpeditionStopReason::PowerShortage, false));
    let o = Overlay::new(None);
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let raw = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let _ = ctx.run_ui(raw, |root| {
        let mut stage = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
        o.draw_expedition_hud(root.ctx(), &mut stage, &info);
        let tracker = stage
            .entries()
            .iter()
            .find(|e| e.id == "expedition_tracker")
            .map(|e| from_layout(e.rect))
            .expect("expedition_tracker placed");
        let report = stage
            .entries()
            .iter()
            .find(|e| e.id == "expedition_report")
            .map(|e| from_layout(e.rect))
            .expect("expedition_report placed");
        assert!(screen.contains_rect(tracker) && screen.contains_rect(report));
        assert!(!tracker.intersects(report));
    });
}

#[test]
fn collapsed_state_hides_report_and_persists_across_reopen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut overlay = Overlay::hosted(dir.path().to_path_buf());
    assert!(!overlay.expedition_collapsed());
    overlay.set_expedition_collapsed(true);
    assert!(overlay.expedition_collapsed());

    let reopened = Overlay::hosted(dir.path().to_path_buf());
    assert!(reopened.expedition_collapsed());

    let ctx = egui::Context::default();
    let mut info = empty_info(mw_ui::skin::Look::Dark);
    info.expedition = Some(sample_hud_view(ExpeditionStopReason::NoPower, false));
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let raw = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let _ = ctx.run_ui(raw, |root| {
        let mut stage = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
        reopened.draw_expedition_hud(root.ctx(), &mut stage, &info);
        let ids: Vec<&str> = stage.entries().iter().map(|e| e.id).collect();
        assert!(ids.contains(&"expedition_tracker"));
        assert!(!ids.contains(&"expedition_report"));
    });
}

#[test]
fn expedition_victory_persists_independently_from_mainline() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut overlay = Overlay::hosted(dir.path().to_path_buf());
    assert!(!overlay.victory_shown);
    assert!(!overlay.expedition_victory_shown);

    overlay.open_expedition_victory(
        (800.0, 600.0),
        mw_play::ExpeditionVictorySummary {
            achieved_at_ms: 210_000,
            delivered_total: 19,
            pumped_ml: 900_000,
            stable_cycles: 3,
        },
    );
    assert!(overlay.victory_open());
    assert_eq!(
        overlay.last_victory_track(),
        Some(VictoryTrack::Pack(EXPEDITION_TRACK_ID))
    );

    let esc = Event::Key {
        key: EguiKey::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    overlay.feed_victory_egui(&[esc], 1.0, (800.0, 600.0));
    assert_eq!(
        overlay.take_victory_action(),
        Some(VictoryAction::ContinuePlay)
    );
    assert!(!overlay.victory_open());
    assert!(overlay.expedition_victory_shown);
    assert!(!overlay.victory_shown);

    let reopened = Overlay::hosted(dir.path().to_path_buf());
    assert!(reopened.expedition_victory_shown);
    assert!(!reopened.victory_shown);
}

#[test]
fn expedition_victory_modal_exposes_shared_semantic_buttons() {
    let mut overlay = Overlay::new(None);
    overlay.open_expedition_victory(
        (800.0, 600.0),
        mw_play::ExpeditionVictorySummary {
            achieved_at_ms: 150_000,
            delivered_total: 12,
            pumped_ml: 600_000,
            stable_cycles: 3,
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
}
