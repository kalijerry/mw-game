//! `bio_hud` 单元测试：核对里程碑计数、结算摘要路线、折叠态及三套外观渲染。

use super::*;
use crate::draw::DrawList;
use crate::skin::Look;

fn sample_view(completed: bool) -> BioHudView {
    BioHudView {
        active: true,
        best_trait_sum: if completed { 10 } else { 7 },
        greenhouse_tier: 3,
        active_greenhouse_slots: 2,
        greenhouse_has_supply: completed,
        functional_bee_count: usize::from(completed),
        bank_key_loci_covered: if completed { 4 } else { 2 },
        bank_key_loci_total: 4,
        distinct_dishes_cooked: if completed { 5 } else { 2 },
        distinct_later_dishes_cooked: usize::from(completed),
        variety_tier: if completed { 3 } else { 1 },
        nutrients_balanced: completed,
        milestones_latched: if completed {
            [true; 5]
        } else {
            [false, false, false, false, false]
        },
        settled: completed,
        settled_at_ms: completed.then_some(125_000),
        collapsed: false,
    }
}

#[test]
fn victory_summary_uses_bio_pack_track_and_formats_stats() {
    let view = sample_view(true);
    assert!(view.all_met());
    assert_eq!(view.completed_count(), 5);
    let summary = build_bio_victory_summary(&view);
    assert_eq!(summary.track, VictoryTrack::Pack("bio"));
    assert_eq!(summary.stats.len(), 5);
    assert_eq!(summary.stats[0].value, "02:05");
    assert_eq!(summary.stats[1].value, "5/5");
    assert_eq!(summary.stats[2].value, "10/9");
    assert_eq!(summary.stats[3].value, "4/4");
    assert_eq!(summary.stats[4].value, "5 (1)");
}

#[test]
fn draw_bio_card_respects_active_collapse_and_all_looks() {
    let mut list = DrawList::default();
    let inactive = BioHudView::default();
    assert!(draw_bio_card(&mut list, (12.0, 12.0), 220.0, &inactive).is_none());

    let mut view = sample_view(false);
    assert!(view.greenhouse_supply_blocked());
    let expanded = draw_bio_card(&mut list, (12.0, 12.0), 220.0, &view).expect("expanded rect");
    view.collapsed = true;
    let collapsed = draw_bio_card(&mut list, (12.0, 12.0), 220.0, &view).expect("collapsed rect");
    assert!(collapsed.h < expanded.h);

    for look in [Look::Dark, Look::Light, Look::Classic] {
        let mut themed = DrawList::default();
        themed.set_look(look);
        themed.set_collect_semantics(true);
        let rect = draw_bio_card(&mut themed, (10.0, 10.0), 220.0, &sample_view(true));
        assert!(rect.is_some());
        assert!(themed
            .semantics
            .as_deref()
            .unwrap_or_default()
            .iter()
            .any(|h| h.id == "bio_hud_card"));
    }
}
