//! 铭刻附魔三页签无头单元测试：布局边界、三页签交互、禁忌刻痕警示与窄屏零裁切。

use super::*;
use crate::action::UiAction;
use crate::draw::DrawList;
use crate::input::{Button, Key, UiEvent};
use mw_items::{ItemRegistry, PlayerInv};

fn sample_view(tab: EnchantTab) -> EnchantView {
    EnchantView {
        tab,
        station_title: "铭刻台".into(),
        player_xp: 120,
        display_level: 4,
        retune_xp: 10,
        retune_catalyst: "石英 ×1".into(),
        can_retune: true,
        target_slot: Some(0),
        secondary_slot: Some(1),
        target_affixes: vec![AffixView {
            id: "quick_hand".into(),
            name: "快手".into(),
            level: 2,
            max_level: 4,
            is_curse: false,
            synergy_tags: vec!["工匠节拍".into()],
        }],
        secondary_affixes: vec![AffixView {
            id: "quick_hand".into(),
            name: "快手".into(),
            level: 2,
            max_level: 4,
            is_curse: false,
            synergy_tags: vec![],
        }],
        target_imprints: 0,
        max_imprints: 2,
        resonance: ResonanceView {
            total_power: 28,
            tier: 3,
            forbidden_unlocked: true,
            lineages: vec![
                LineageShare {
                    id: "archive".into(),
                    label: "典籍".into(),
                    permille: 400,
                    power: 12,
                },
                LineageShare {
                    id: "abyssal".into(),
                    label: "深渊".into(),
                    permille: 200,
                    power: 6,
                },
            ],
            catalysts: vec![CatalystView {
                name: "典籍书架".into(),
                lineage_label: "典籍".into(),
                counted: 4,
                raw_count: 5,
                cap: 4,
                power: 12,
            }],
        },
        offers: vec![
            OfferCardView {
                route_index: 0,
                title: "稳健铭刻".into(),
                xp_cost: 60,
                catalyst_name: "植物纤维".into(),
                catalyst_count: 3,
                catalyst_have: 10,
                affixes: vec![AffixView {
                    id: "quick_hand".into(),
                    name: "快手".into(),
                    level: 3,
                    max_level: 4,
                    is_curse: false,
                    synergy_tags: vec![],
                }],
                has_curse: false,
                curse_warning: None,
                locked_reason: None,
                affordable: true,
            },
            OfferCardView {
                route_index: 2,
                title: "禁忌冒险".into(),
                xp_cost: 60,
                catalyst_name: "石英".into(),
                catalyst_count: 3,
                catalyst_have: 10,
                affixes: vec![AffixView {
                    id: "curse_greed".into(),
                    name: "贪婪刻痕".into(),
                    level: 1,
                    max_level: 1,
                    is_curse: true,
                    synergy_tags: vec![],
                }],
                has_curse: true,
                curse_warning: Some("双刃禁忌刻痕：伴随副作用".into()),
                locked_reason: None,
                affordable: true,
            },
        ],
        reforge_mode: ReforgeMode::Upgrade,
        selected_affix: Some("quick_hand".into()),
        locked_affixes: vec![],
        reforge_pool_preview: None,
        reforge_preview: Some(ReforgePreviewView {
            mode: ReforgeMode::Upgrade,
            xp_cost: 50,
            extra_cost: "石英 ×1".into(),
            result_affixes: vec![AffixView {
                id: "quick_hand".into(),
                name: "快手".into(),
                level: 3,
                max_level: 4,
                is_curse: false,
                synergy_tags: vec![],
            }],
            can_apply: true,
            reject_reason: None,
        }),
        cleanse_entries: vec![CleanseEntryView {
            affix: AffixView {
                id: "quick_hand".into(),
                name: "快手".into(),
                level: 2,
                max_level: 4,
                is_curse: false,
                synergy_tags: vec![],
            },
            cleanse_xp_refund: 10,
            cleanse_xp_cost: 0,
            extract_xp_cost: 12,
            can_cleanse: true,
            cleanse_reason: None,
            can_extract: true,
            extract_reason: None,
        }],
        feedback: None,
    }
}

#[test]
fn three_tabs_draw_cleanly_on_standard_and_compact_viewports() {
    let reg = ItemRegistry::default();
    let player = PlayerInv::new();
    for size in [(1280.0, 720.0), (844.0, 390.0), (640.0, 360.0)] {
        for tab in EnchantTab::ALL {
            let screen = EnchantScreen::new(size, sample_view(tab));
            let panel = screen.panel_rect();
            assert!(
                panel.x >= 0.0
                    && panel.y >= 0.0
                    && panel.right() <= size.0 + 0.5
                    && panel.bottom() <= size.1 + 0.5,
                "size={size:?} tab={tab:?} panel={panel:?} out of bounds"
            );
            let mut out = DrawList::default();
            screen.draw(&reg, &player, &mut out);
            assert!(out.clips_balanced(), "clip stack unbalanced");
            if tab == EnchantTab::Inscribe {
                assert!(out.texts().any(|t| t.contains("双刃禁忌刻痕")));
                assert!(out.texts().any(|t| t.contains("P=28")));
            }
        }
    }
}

#[test]
fn clicking_tabs_and_actions_emits_expected_commands() {
    let mut screen = EnchantScreen::new((1280.0, 720.0), sample_view(EnchantTab::Inscribe));
    let tab1 = screen.tab_rect(1).unwrap();
    screen.event(&UiEvent::Move {
        x: tab1.x + 8.0,
        y: tab1.y + 8.0,
    });
    let acts = screen.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(
        acts,
        vec![UiAction::Enchant(EnchantCmd::SwitchTab(
            EnchantTab::Reforge
        ))]
    );

    let acts = screen.event(&UiEvent::Key(Key::NextPage));
    assert_eq!(
        acts,
        vec![UiAction::Enchant(EnchantCmd::SwitchTab(
            EnchantTab::Cleanse
        ))]
    );

    let acts = screen.event(&UiEvent::Key(Key::Escape));
    assert_eq!(acts, vec![UiAction::Closed]);
}
