//! 战斗 HUD 只读组件与 `VictoryTrack::Pack("combat")` 通关结算摘要单元测试。

use super::*;
use crate::draw::DrawList;
use crate::input::{Key, UiEvent};
use crate::skin::Look;
use crate::victory_overlay::{VictoryAction, VictoryOverlay, VictoryTrack};

#[test]
fn wave_and_prep_banners_emit_semantics_across_looks() {
    for look in [Look::Dark, Look::Light, Look::Classic] {
        let mut list = DrawList::default();
        list.set_look(look);
        list.set_collect_semantics(true);
        let prep = CombatBannerView {
            prep_remaining_ms: Some(2_400),
            ..Default::default()
        };
        assert!(draw_wave_banner(&mut list, 400.0, 12.0, 300.0, &prep).is_some());
        assert!(list
            .semantics
            .as_deref()
            .unwrap_or_default()
            .iter()
            .any(|n| n.id == "combat_wave_banner"));

        let mut list2 = DrawList::default();
        list2.set_look(look);
        list2.set_collect_semantics(true);
        let wave = CombatBannerView {
            wave: Some((2, 3, 14_200)),
            ..Default::default()
        };
        assert!(draw_wave_banner(&mut list2, 400.0, 12.0, 300.0, &wave).is_some());
        assert!(list2
            .semantics
            .as_deref()
            .unwrap_or_default()
            .iter()
            .any(|n| n.id == "combat_wave_banner"));
    }
}

#[test]
fn boss_banner_and_shield_chip_render_accessible_text_states() {
    let mut list = DrawList::default();
    list.set_collect_semantics(true);
    let boss = CombatBossView {
        phase: 2,
        hp: 45,
        max_hp: 90,
        affixes: vec!["base:affix_sturdy".into()],
        enrage_remaining_ms: 35_000,
    };
    assert!(draw_boss_banner(&mut list, 400.0, 12.0, 320.0, &boss).is_some());
    assert!(list
        .semantics
        .as_deref()
        .unwrap_or_default()
        .iter()
        .any(|n| n.id == "combat_boss_bar"));

    assert!(draw_shield_chip(&mut list, 400.0, 80.0, 20, 20, false, false).is_none());
    assert!(draw_shield_chip(&mut list, 400.0, 80.0, 12, 20, true, false).is_some());
    assert!(draw_shield_chip(&mut list, 400.0, 110.0, 0, 20, false, true).is_some());
    assert!(draw_shield_chip(&mut list, 400.0, 140.0, 8, 20, false, false).is_some());
    assert_eq!(
        list.semantics
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter(|n| n.id == "combat_shield_status")
            .count(),
        3
    );
}

#[test]
fn combat_victory_summary_reuses_victory_overlay_and_semantics() {
    let summary = build_combat_victory_summary(3, true, 95_000, 18, 17);
    assert_eq!(summary.track, VictoryTrack::Pack("combat"));
    assert_eq!(summary.stats.len(), 5);
    assert_eq!(summary.stats[0].value, "#3");
    assert_eq!(summary.stats[1].value, "01:35");
    assert_eq!(summary.stats[2].value, "18");
    assert_eq!(summary.stats[3].value, "17");

    let mut overlay = VictoryOverlay::new((800.0, 600.0), summary);
    let mut list = DrawList::default();
    list.set_collect_semantics(true);
    overlay.draw(&mut list, false);
    let nodes = list.semantics.as_deref().unwrap_or_default();
    for id in [
        "victory_dialog",
        "victory_credits",
        "victory_continue",
        "victory_return_title",
    ] {
        assert!(nodes.iter().any(|n| n.id == id), "missing {id}");
    }
    assert_eq!(
        overlay.event(&UiEvent::Key(Key::Enter)),
        Some(VictoryAction::ContinuePlay)
    );
}
