//! SiteScreen specialized layout test fixtures (reused by `tests_layouts`).

use crate::machine::Tone;
use crate::site_diagram::{Layer, Mark};
use crate::site_screen::{
    BioCard, BioFactor, BioView, BlueprintItem, BlueprintView, EssenceChip, EssenceView,
    PowerUnitView, PowerView, ResearchNode, ResearchNodeState, TradeOfferView, TradeSide,
    TradeView,
};
use mw_items::ItemId;

pub(super) fn sample_layers() -> Vec<Layer> {
    (0..4)
        .map(|i| Layer {
            label: format!("L{}", i + 1),
            width: 12,
            depth: 8,
            cells: vec![
                (0, 0, Mark::Controller),
                (1, 0, Mark::Present),
                (2, 0, Mark::Missing),
                (3, 0, Mark::Wrong),
            ],
        })
        .collect()
}

pub(super) fn sample_power() -> (Vec<String>, PowerView) {
    let buttons = vec!["scram_all".into(), "scram_1".into(), "restart_2".into()];
    let unit = |label: &str, status: &str, tone, action_idx, danger_action| PowerUnitView {
        label: label.into(),
        status: status.into(),
        tone,
        detail: Some("status note".into()),
        action_idx,
        danger_action,
    };
    let view = PowerView {
        output_label: "output".into(),
        output_value: "14800 W".into(),
        load_ratio: 0.72,
        running_units: 3,
        total_units: 5,
        fault_units: 2,
        units: vec![
            unit("turbine", "2 / 3", Tone::Running, Some(2), false),
            unit("core", "1 / 2", Tone::Blocked, None, true),
        ],
        scram_all_idx: Some(0),
        scram_indices: vec![1],
        notes: vec![("4 65 -7".into(), Tone::Quiet)],
    };
    (buttons, view)
}

pub(super) fn sample_blueprint() -> (Vec<String>, BlueprintView) {
    let buttons = vec!["build".into(), "look_gap".into(), "hide_gap".into()];
    let items = (0..18)
        .map(|i| BlueprintItem {
            item: Some(ItemId(i)),
            color: [120, 140, 180],
            name: format!("casing_{i}"),
            needed: i + 1,
        })
        .collect();
    let view = BlueprintView {
        layers: sample_layers(),
        items,
        total_missing: 171,
        wrong_count: 3,
        single_layer: true,
        selected_layer: 0,
        gap_look_idx: Some(1),
        gap_toggle_idx: Some(2),
        gap_hidden: false,
        primary_action_idx: Some(0),
        hall_action_idx: None,
        legend: ["ok".into(), "miss".into(), "wrong".into(), "core".into()],
        notes: Vec::new(),
    };
    (buttons, view)
}

pub(super) fn sample_bio() -> (Vec<String>, BioView) {
    let buttons = vec!["next_crop".into(), "plant".into(), "put_seed".into()];
    let view = BioView {
        factors: vec![
            BioFactor {
                label: "temp".into(),
                value_text: "+1".into(),
                ratio: 0.75,
                fluid: false,
            },
            BioFactor {
                label: "water".into(),
                value_text: "600".into(),
                ratio: 0.6,
                fluid: true,
            },
        ],
        cards: vec![BioCard {
            item: Some(ItemId(1)),
            color: [90, 180, 110],
            label: "slots".into(),
            value: "6 / 8".into(),
            tone: Tone::Running,
            progress: Some(0.75),
        }],
        control_count: 2,
    };
    (buttons, view)
}

pub(super) fn sample_essence() -> (Vec<String>, EssenceView) {
    let chip = |l: &str, count, color| EssenceChip {
        label: l.into(),
        count,
        color,
    };
    let node = |l: &str, state, cost, action_idx| ResearchNode {
        label: l.into(),
        state,
        cost,
        action_idx,
    };
    let view = EssenceView {
        stats: vec![("samples".into(), "12".into(), Tone::Quiet)],
        chips: vec![
            chip("rigid", 8, [146, 166, 184]),
            chip("flow", 4, [74, 163, 232]),
        ],
        nodes: vec![
            node("conduct", ResearchNodeState::Ready, vec![], Some(1)),
            node(
                "reforge",
                ResearchNodeState::Locked,
                vec![chip("heat", 6, [240, 128, 72])],
                None,
            ),
            node("intro", ResearchNodeState::Unlocked, vec![], None),
        ],
    };
    (vec!["register".into(), "unlock_conduct".into()], view)
}

pub(super) fn sample_trade() -> (Vec<String>, TradeView) {
    let offer = |item,
                 name: &str,
                 count,
                 coins,
                 side,
                 ready,
                 sold_out,
                 action_idx,
                 quick_action_idx: Option<usize>| TradeOfferView {
        item,
        color: [180, 175, 110],
        name: name.into(),
        count,
        coins,
        side,
        ready,
        sold_out,
        action_idx,
        tier: 1,
        remaining: if sold_out { 0 } else { 4 },
        daily_limit: 4,
        discount_permille: if ready { -200 } else { 0 },
        predictable: true,
        meta_label: None,
        quick_lots: if quick_action_idx.is_some() { 2 } else { 0 },
        quick_action_idx,
    };
    let view = TradeView {
        villager_name: "Linsui".into(),
        profession: "Farmer".into(),
        coins_label: "120 pts".into(),
        coins_value: 120,
        tier_label: "Novice · XP 4/10".into(),
        cured_stacks: 1,
        hero_active: true,
        offers: vec![
            offer(
                Some(ItemId(2)),
                "berry",
                8,
                12,
                TradeSide::Sell,
                true,
                false,
                0,
                Some(3),
            ),
            offer(
                Some(ItemId(3)),
                "iron_ingot",
                2,
                30,
                TradeSide::Buy,
                false,
                false,
                1,
                None,
            ),
            offer(None, "pickaxe", 1, 80, TradeSide::Buy, false, true, 2, None),
        ],
    };
    (
        vec![
            "sell_berry".into(),
            "buy_iron".into(),
            "buy_pick".into(),
            "quick_sell_berry".into(),
        ],
        view,
    )
}
