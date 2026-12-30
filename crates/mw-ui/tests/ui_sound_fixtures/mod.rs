//! `ui_sound_new_screens` 共享视图夹具（铭刻、五大专题站点与车队蓝图）。

use mw_items::ItemId;
use mw_ui::enchant_screen::{
    AffixView, EnchantTab, EnchantView, OfferCardView, ReforgeMode, ResonanceView,
};
use mw_ui::fleet_screen::{BlueprintCard, BlueprintCategory, BlueprintPartItem, DockRow, FleetRow};
use mw_ui::machine::Tone;
use mw_ui::site_diagram::{Layer, Mark};
use mw_ui::site_screen::{
    BioCard, BioFactor, BioView, BlueprintItem, BlueprintView, EssenceChip, EssenceView,
    PowerUnitView, PowerView, ResearchNode, ResearchNodeState, TradeOfferView, TradeSide,
    TradeView,
};
use mw_ui::{DietBuffsView, DietView, SiteView};

pub fn sample_diet() -> DietView {
    DietView {
        enabled: true,
        bar: 16,
        max: 20,
        saturation_milli: 3000,
        nutrients: [70, 50, 40, 80],
        variety: 6,
        buffs: DietBuffsView {
            move_speed: 4,
            regen: 6,
            melee: 2,
            fall_damage: -5,
            mine: 4,
        },
    }
}

pub fn sample_enchant_view() -> EnchantView {
    EnchantView {
        tab: EnchantTab::Inscribe,
        station_title: "铭刻台".into(),
        player_xp: 80,
        display_level: 3,
        retune_xp: 10,
        retune_catalyst: "石英 ×1".into(),
        can_retune: false,
        target_slot: Some(0),
        secondary_slot: None,
        target_affixes: vec![],
        secondary_affixes: vec![],
        target_imprints: 0,
        max_imprints: 2,
        resonance: ResonanceView::default(),
        offers: vec![OfferCardView {
            route_index: 0,
            title: "稳健铭刻".into(),
            xp_cost: 90,
            catalyst_name: "植物纤维".into(),
            catalyst_count: 3,
            catalyst_have: 0,
            affixes: vec![AffixView {
                id: "quick_hand".into(),
                name: "快手".into(),
                level: 1,
                max_level: 4,
                is_curse: false,
                synergy_tags: vec![],
            }],
            has_curse: false,
            curse_warning: None,
            locked_reason: None,
            affordable: false,
        }],
        reforge_mode: ReforgeMode::Upgrade,
        selected_affix: None,
        locked_affixes: vec![],
        reforge_pool_preview: None,
        reforge_preview: None,
        cleanse_entries: vec![],
        feedback: None,
    }
}

pub fn sample_sites() -> Vec<(&'static str, Vec<String>, SiteView)> {
    let layer = Layer {
        label: "L1".into(),
        width: 4,
        depth: 4,
        cells: vec![(0, 0, Mark::Controller), (1, 0, Mark::Missing)],
    };
    vec![
        (
            "power",
            vec!["scram_all".into(), "scram_1".into(), "restart".into()],
            SiteView::Power(PowerView {
                output_label: "output".into(),
                output_value: "1200 W".into(),
                load_ratio: 0.6,
                running_units: 1,
                total_units: 2,
                fault_units: 1,
                units: vec![PowerUnitView {
                    label: "turbine".into(),
                    status: "1/2".into(),
                    tone: Tone::Running,
                    detail: None,
                    action_idx: Some(2),
                    danger_action: false,
                }],
                scram_all_idx: Some(0),
                scram_indices: vec![1],
                notes: vec![],
            }),
        ),
        (
            "blueprint",
            vec!["build".into()],
            SiteView::Blueprint(BlueprintView {
                layers: vec![layer.clone(), layer],
                items: vec![BlueprintItem {
                    item: Some(ItemId(0)),
                    color: [120, 140, 160],
                    name: "casing".into(),
                    needed: 4,
                }],
                total_missing: 4,
                wrong_count: 0,
                single_layer: true,
                selected_layer: 0,
                gap_look_idx: None,
                gap_toggle_idx: None,
                gap_hidden: false,
                primary_action_idx: Some(0),
                hall_action_idx: None,
                legend: ["ok".into(), "miss".into(), "wrong".into(), "core".into()],
                notes: vec![],
            }),
        ),
        (
            "bio",
            vec!["plant".into()],
            SiteView::Bio(BioView {
                factors: vec![BioFactor {
                    label: "water".into(),
                    value_text: "600".into(),
                    ratio: 0.6,
                    fluid: true,
                }],
                cards: vec![BioCard {
                    item: Some(ItemId(1)),
                    color: [90, 180, 110],
                    label: "slots".into(),
                    value: "3/4".into(),
                    tone: Tone::Running,
                    progress: Some(0.75),
                }],
                control_count: 1,
            }),
        ),
        (
            "essence",
            vec!["unlock".into()],
            SiteView::Essence(EssenceView {
                stats: vec![("samples".into(), "6".into(), Tone::Quiet)],
                chips: vec![EssenceChip {
                    label: "flow".into(),
                    count: 4,
                    color: [74, 163, 232],
                }],
                nodes: vec![ResearchNode {
                    label: "conduct".into(),
                    state: ResearchNodeState::Ready,
                    cost: vec![],
                    action_idx: Some(0),
                }],
            }),
        ),
        (
            "trade",
            vec!["sell".into()],
            SiteView::Trade(TradeView {
                villager_name: "Linsui".into(),
                profession: "Farmer".into(),
                coins_label: "80".into(),
                coins_value: 80,
                tier_label: "Novice".into(),
                cured_stacks: 0,
                hero_active: false,
                offers: vec![TradeOfferView {
                    item: Some(ItemId(2)),
                    color: [180, 170, 110],
                    name: "berry".into(),
                    count: 4,
                    coins: 12,
                    side: TradeSide::Sell,
                    ready: true,
                    sold_out: false,
                    action_idx: 0,
                    tier: 1,
                    remaining: 4,
                    daily_limit: 4,
                    discount_permille: 0,
                    predictable: true,
                    meta_label: None,
                    quick_lots: 1,
                    quick_action_idx: None,
                }],
            }),
        ),
    ]
}

pub fn sample_fleet_data() -> (Vec<BlueprintCard>, Vec<DockRow>, Vec<FleetRow>) {
    let bps = vec![BlueprintCard {
        id: "car".into(),
        name: "Car".into(),
        category: BlueprintCategory::Land,
        size: [5, 3, 7],
        total_blocks: 24,
        parts: vec![BlueprintPartItem {
            key: "base:planks".into(),
            label: "Wood".into(),
            need: 10,
            have: 10,
        }],
    }];
    let docks = vec![
        DockRow {
            number: 1,
            name: "Alpha".into(),
            pos: [0, 70, 0],
            powered: true,
        },
        DockRow {
            number: 2,
            name: "Beta".into(),
            pos: [90, 70, 0],
            powered: false,
        },
    ];
    let fleet = vec![FleetRow {
        id: 1,
        label: "Car".into(),
        category: BlueprintCategory::Land,
        pos: [0, 70, 0],
        asleep: false,
        driving: false,
        docked: true,
        low_power: false,
        flood_pct: 0.0,
    }];
    (bps, docks, fleet)
}
