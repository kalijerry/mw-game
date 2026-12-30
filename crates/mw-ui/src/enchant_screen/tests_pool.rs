//! 重铸池子模式无头单元测试：候选池、千分比概率区间、锁定项与保底率渲染及交互。

use super::*;
use crate::action::UiAction;
use crate::draw::DrawList;
use crate::input::{Button, UiEvent};
use crate::ui_audio::UiSound;
use crate::widgets::segment_rects;
use mw_items::{ItemRegistry, PlayerInv};

#[cfg(test)]
fn pool_view() -> EnchantView {
    let locked = AffixView {
        id: "quick_hand".into(),
        name: "快手".into(),
        level: 2,
        max_level: 4,
        is_curse: false,
        synergy_tags: vec![],
    };
    EnchantView {
        tab: EnchantTab::Reforge,
        station_title: "重铸融合台".into(),
        player_xp: 120,
        display_level: 4,
        target_slot: Some(0),
        target_affixes: vec![
            locked.clone(),
            AffixView {
                id: "hardened".into(),
                name: "坚韧".into(),
                level: 1,
                max_level: 3,
                is_curse: false,
                synergy_tags: vec![],
            },
        ],
        reforge_mode: ReforgeMode::Pool,
        locked_affixes: vec!["quick_hand".into()],
        reforge_pool_preview: Some(ReforgePoolPreviewView {
            locked_affixes: vec![locked],
            max_locks: 1,
            roll_slots: 1,
            pool: vec![
                ReforgePoolEntryView {
                    id: "sharp_edge".into(),
                    name: "锋锐".into(),
                    lineage_label: "晶脉".into(),
                    prob_permille: 600,
                    range_start_permille: 0,
                    range_end_permille: 600,
                },
                ReforgePoolEntryView {
                    id: "deep_guard".into(),
                    name: "深护".into(),
                    lineage_label: "典籍".into(),
                    prob_permille: 400,
                    range_start_permille: 600,
                    range_end_permille: 1000,
                },
            ],
            essence_cost: 22,
            xp_cost: 24,
            max_level_chance_permille: 500,
            pity_count: 1,
            pity_threshold: 4,
            can_roll: true,
            reject_reason: None,
        }),
        ..EnchantView::default()
    }
}

#[test]
fn reforge_pool_draws_pool_ranges_locks_and_pity_across_viewports() {
    let reg = ItemRegistry::default();
    let player = PlayerInv::new();
    for size in [(1280.0, 720.0), (844.0, 390.0), (640.0, 360.0)] {
        let screen = EnchantScreen::new(size, pool_view());
        let panel = screen.panel_rect();
        assert!(
            panel.x >= 0.0
                && panel.y >= 0.0
                && panel.right() <= size.0 + 0.5
                && panel.bottom() <= size.1 + 0.5,
            "size={size:?} panel={panel:?} out of bounds"
        );
        let mut out = DrawList::default();
        screen.draw(&reg, &player, &mut out);
        assert!(out.clips_balanced(), "clip stack unbalanced");
        let texts: Vec<&str> = out.texts().collect();
        assert!(texts.iter().any(|t| t.contains("已锁")));
        assert!(texts.iter().any(|t| t.contains("已锁定：快手")));
        assert!(texts.iter().any(|t| t.contains("50.0%")));
        assert!(texts.iter().any(|t| t.contains("锋锐")));
        assert!(texts.iter().any(|t| t.contains("[0‰..600‰)")));
    }
}

#[test]
fn reforge_pool_mode_switch_and_lock_toggle_respect_limit() {
    let mut view = pool_view();
    view.reforge_mode = ReforgeMode::Imprint;
    view.locked_affixes.clear();
    let mut screen = EnchantScreen::new((1280.0, 720.0), view);
    let work = screen.layout().work;
    let mode_bar = screen.reforge_rects(work).mode_bar;
    let segs = segment_rects(mode_bar, ReforgeMode::ALL.len());
    screen.event(&UiEvent::Move {
        x: segs[3].x + 6.0,
        y: segs[3].y + 6.0,
    });
    let acts = screen.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(
        acts,
        vec![UiAction::Enchant(EnchantCmd::SetReforgeMode(
            ReforgeMode::Pool
        ))]
    );

    let pills = screen.reforge_rects(work).affix_pills;
    screen.event(&UiEvent::Move {
        x: pills[0].0.x + 8.0,
        y: pills[0].0.y + 8.0,
    });
    let lock_acts = screen.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(
        lock_acts,
        vec![UiAction::Enchant(EnchantCmd::ToggleReforgeLock(
            "quick_hand".into()
        ))]
    );
    assert_eq!(screen.view.locked_affixes, vec!["quick_hand"]);

    // 达到 max_locks = 1 后，再锁第二条应拒绝并播放 Denied。
    screen.event(&UiEvent::Move {
        x: pills[1].0.x + 8.0,
        y: pills[1].0.y + 8.0,
    });
    let denied = screen.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert!(denied.is_empty());
    assert!(screen.take_sounds().contains(&UiSound::Denied));

    // 再次点击已锁定项应解除锁定。
    screen.event(&UiEvent::Move {
        x: pills[0].0.x + 8.0,
        y: pills[0].0.y + 8.0,
    });
    let unlock_acts = screen.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(
        unlock_acts,
        vec![UiAction::Enchant(EnchantCmd::ToggleReforgeLock(
            "quick_hand".into()
        ))]
    );
    assert!(screen.view.locked_affixes.is_empty());
}
