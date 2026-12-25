//! `mw-ui::magic_hud` 单元测试：四态 HUD 渲染、语义节点、三种外观与通关摘要构建。

use super::*;
use crate::draw::{DrawList, UiRole};
use crate::skin::Look;
use crate::victory_overlay::{VictoryOverlay, VictoryTrack};

#[test]
fn initial_low_field_halt_and_collapsed_states_expose_semantics() {
    // 1. 初始阶段
    let init = MagicHudView::default();
    assert!(!init.field_low());
    assert_eq!(init.stage_key(), "ui.magic.hud.stage.research");
    assert!(init.banner_text().is_none());

    let mut out = DrawList::default();
    out.set_collect_semantics(true);
    let r = draw_magic_hud_card(&mut out, (12.0, 12.0), 300.0, &init).expect("card");
    assert!(r.w <= 300.0 && r.h > 30.0);
    assert!(out
        .hints()
        .iter()
        .any(|h| h.id == "magic_hud_card" && h.role == UiRole::Label));
    assert!(draw_magic_warp_banner(&mut out, 400.0, 10.0, 320.0, &init).is_none());

    // 2. 谐场低于 25% 警告
    let low = MagicHudView {
        field_pct: 18,
        ..MagicHudView::default()
    };
    assert!(low.field_low());
    let mut out_low = DrawList::default();
    out_low.set_collect_semantics(true);
    draw_magic_hud_card(&mut out_low, (12.0, 12.0), 300.0, &low).expect("low card");
    assert!(out_low
        .hints()
        .iter()
        .any(|h| h.id == "magic_field_warning"));
    let banner = draw_magic_warp_banner(&mut out_low, 400.0, 10.0, 320.0, &low).expect("banner");
    assert!(banner.w >= 160.0);
    assert!(out_low
        .hints()
        .iter()
        .any(|h| h.id == "magic_warp_banner" && h.value.as_deref() == Some("field_low")));

    // 3. 失稳停机
    let halt = MagicHudView {
        warp_counter: 40,
        warp_alert: MagicWarpAlert::Stop,
        ..MagicHudView::default()
    };
    let mut out_halt = DrawList::default();
    out_halt.set_collect_semantics(true);
    draw_magic_hud_card(&mut out_halt, (12.0, 12.0), 300.0, &halt).expect("halt card");
    assert!(out_halt.hints().iter().any(|h| h.id == "magic_warp_alert"));
    draw_magic_warp_banner(&mut out_halt, 400.0, 10.0, 360.0, &halt).expect("halt banner");
    assert!(out_halt
        .hints()
        .iter()
        .any(|h| h.id == "magic_warp_banner" && h.value.as_deref() == Some("stop")));

    // 4. 收起态 + 多外观
    for look in [Look::Dark, Look::Light, Look::Classic] {
        let collapsed = MagicHudView {
            collapsed: true,
            warp_counter: 22,
            warp_alert: MagicWarpAlert::Warn,
            ..MagicHudView::default()
        };
        let mut out_col = DrawList {
            look,
            ..DrawList::default()
        };
        let rc = draw_magic_hud_card(&mut out_col, (12.0, 12.0), 300.0, &collapsed).expect("col");
        assert!(rc.w <= 300.0 && rc.h < r.h);
        assert!(out_col.hints().is_empty());
    }
}

#[test]
fn victory_summary_reuses_pack_magic_track() {
    let summary = build_magic_victory_summary(MagicVictorySummaryInput {
        settled_at_ms: 125_000,
        completed_count: 5,
        total_count: 5,
        research_done: 7,
        research_total: 7,
        milestones_done: 7,
        milestones_total: 7,
    });
    assert_eq!(summary.track, VictoryTrack::Pack("magic"));
    assert_eq!(summary.stats.len(), 4);
    assert_eq!(summary.stats[0].value, "02:05");
    assert_eq!(summary.stats[1].value, "5 / 5");

    let overlay = VictoryOverlay::new((800.0, 600.0), summary);
    let mut out = DrawList::default();
    out.set_collect_semantics(true);
    overlay.draw(&mut out, false);
    assert!(out.hints().iter().any(|h| h.id == "victory_dialog"));
    assert!(out.hints().iter().any(|h| h.id == "victory_continue"));
    assert!(out.hints().iter().any(|h| h.id == "victory_return_title"));
}
