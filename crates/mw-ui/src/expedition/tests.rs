//! 废城探险只读 HUD 组件与通关结算摘要单元测试。

use super::*;
use crate::draw::{DrawCmd, DrawList};
use crate::victory_overlay::{VictoryOverlay, VictoryTrack};

fn collect_texts(list: &DrawList) -> Vec<String> {
    list.cmds
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCmd::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn sample_view(collapsed: bool, stop: ExpeditionStopReason, victory: bool) -> ExpeditionHudView {
    ExpeditionHudView {
        lighting: ExpeditionOrderView {
            title_key: "ui.expedition.order.lighting",
            complete: false,
            rows: vec![
                ExpeditionOrderRow {
                    item: "gear".into(),
                    delivered: 2,
                    total: 3,
                },
                ExpeditionOrderRow {
                    item: "cable".into(),
                    delivered: 4,
                    total: 4,
                },
            ],
        },
        drainage: ExpeditionOrderView {
            title_key: "ui.expedition.order.drainage",
            complete: true,
            rows: Vec::new(),
        },
        lift: ExpeditionOrderView {
            title_key: "ui.expedition.order.lift",
            complete: false,
            rows: vec![ExpeditionOrderRow {
                item: "circuit".into(),
                delivered: 0,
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
        water_ml: 900_000,
        dry_ml: 300_000,
        pumped_ml: 300_000,
        usable_filters: 2,
        in_transit_filters: 1,
        filter_gap: 3,
        stable_service_cycles: 1,
        required_service_cycles: 3,
        current_stop: stop,
        report: Some(ExpeditionReturnReportView {
            from_ms: 0,
            to_ms: 120_000,
            longest_stop: stop,
            longest_stop_ms: 45_000,
            delivered_total: 6,
            in_transit: 1,
            shortfall: 3,
        }),
        victory_achieved: victory,
        achieved_at_ms: victory.then_some(180_000),
        collapsed,
    }
}

#[test]
fn tracker_card_shows_missing_parts_power_water_and_stop_reason() {
    let view = sample_view(false, ExpeditionStopReason::PowerShortage, false);
    let mut list = DrawList::default();
    let rect = draw_tracker_card(&mut list, (12.0, 12.0), 360.0, &view).expect("card rect");
    assert!(rect.w >= 156.0 && rect.h > 40.0);
    let texts = collect_texts(&list).join("\n");
    assert!(texts.contains("gear"));
    assert!(texts.contains("10"));
    assert!(texts.contains("900L"));
    assert!(texts.contains("300L"));
    assert!(texts.contains("1 / 3"));
}

#[test]
fn collapsed_tracker_card_renders_only_compact_header() {
    let open = sample_view(false, ExpeditionStopReason::None, false);
    let collapsed = sample_view(true, ExpeditionStopReason::None, false);
    let mut list_open = DrawList::default();
    let mut list_col = DrawList::default();
    let r_open = draw_tracker_card(&mut list_open, (12.0, 12.0), 360.0, &open).unwrap();
    let r_col = draw_tracker_card(&mut list_col, (12.0, 12.0), 360.0, &collapsed).unwrap();
    assert!(r_col.h < r_open.h);
    assert_eq!(collect_texts(&list_col).len(), 1);
}

#[test]
fn return_report_renders_longest_stop_and_batch_counts() {
    let view = sample_view(false, ExpeditionStopReason::TankFull, false);
    let report = view.report.unwrap();
    let mut list = DrawList::default();
    let rect = draw_return_report(&mut list, (12.0, 120.0), 360.0, &report).expect("report rect");
    assert!(rect.h > 24.0);
    let texts = collect_texts(&list).join("\n");
    assert!(texts.contains("00:45"));
    assert!(texts.contains("6"));
    assert!(texts.contains("1"));
    assert!(texts.contains("3"));
}

#[test]
fn victory_summary_reuses_victory_overlay_with_pack_expedition_track() {
    let summary = build_expedition_victory_summary(185_000, 19, 900_000, 3);
    assert_eq!(summary.track, VictoryTrack::Pack("expedition"));
    assert_eq!(summary.stats.len(), 4);
    assert_eq!(summary.stats[0].value, "03:05");
    assert_eq!(summary.stats[1].value, "19");
    assert_eq!(summary.stats[2].value, "900 L");
    assert_eq!(summary.stats[3].value, "3");

    let mut overlay = VictoryOverlay::new((800.0, 600.0), summary);
    let mut list = DrawList::default();
    list.set_collect_semantics(true);
    overlay.draw(&mut list, false);
    let ids: Vec<&str> = list
        .semantics
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    for required in [
        "victory_dialog",
        "victory_credits",
        "victory_continue",
        "victory_return_title",
    ] {
        assert!(
            ids.contains(&required),
            "missing semantic id {required}: {ids:?}"
        );
    }
    let _ = overlay.take_sounds();
}
