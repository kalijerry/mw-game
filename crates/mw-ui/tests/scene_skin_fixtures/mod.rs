//! S16 高频场景皮肤回归测试共享视图夹具（机器、铭刻、砂床与车队测试桩）。

use mw_items::Inventory;
use mw_ui::casting::{CastCell, CastingView};
use mw_ui::draw::{Color, DrawList, Rect};
use mw_ui::enchant_screen::{
    AffixView, CleanseEntryView, EnchantTab, EnchantView, LineageShare, OfferCardView, ReforgeMode,
    ReforgePreviewView, ResonanceView,
};
use mw_ui::fleet_screen::{
    BlueprintCard, BlueprintCategory, BlueprintPartItem, DockRow, FleetRow, FleetScreen,
};
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec, Tone};
use mw_ui::vehicle_hud::{DockLights, VehicleHudModel, VehicleKeyPrompt, VehicleMode};

/// 抽取 `DrawList` 中全部皮肤槽位名。
pub fn skin_keys(list: &DrawList) -> Vec<&'static str> {
    list.skins.iter().map(|s| s.element).collect()
}

/// 断言 `keys` 包含全部预期槽位名。
pub fn assert_has_all(keys: &[&str], expected: &[&str], scene: &str) {
    for need in expected {
        assert!(keys.contains(need), "{scene} 缺少 {need:?}，实际: {keys:?}");
    }
}

/// 覆盖进度、燃料、流体三类量表的机器测试桩。
pub struct StubMachine(MachineSpec, Inventory);

impl StubMachine {
    pub fn new() -> Self {
        let g = |x, y, w, h, kind| GaugeSpec {
            rect: Rect::new(x, y, w, h),
            kind,
            label: String::new(),
        };
        let s = |x, y, role| SlotSpec { x, y, role };
        Self(
            MachineSpec {
                title: "ui.machine.furnace".into(),
                height: 110.0,
                slots: vec![
                    s(20.0, 32.0, SlotRole::Input),
                    s(160.0, 32.0, SlotRole::Output),
                ],
                gauges: vec![
                    g(70.0, 42.0, 76.0, 14.0, GaugeKind::Progress),
                    g(200.0, 26.0, 14.0, 64.0, GaugeKind::Energy),
                    g(
                        220.0,
                        26.0,
                        14.0,
                        64.0,
                        GaugeKind::Fluid(Color::rgb(0x3b8ed6)),
                    ),
                ],
            },
            Inventory::new(2),
        )
    }
}

impl MachineModel for StubMachine {
    fn spec(&self) -> &MachineSpec {
        &self.0
    }
    fn inv(&self) -> &Inventory {
        &self.1
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.1
    }
    fn gauge(&self, _: usize) -> (u64, u64) {
        (50, 100)
    }
    fn tone(&self) -> Tone {
        Tone::Running
    }
    fn status(&self) -> Option<String> {
        Some("运转中".into())
    }
}

/// 构造包含共鸣阵、候选路线、重铸预览与解刻条目的铭刻视图。
pub fn sample_enchant_view() -> EnchantView {
    let affix = AffixView {
        id: "sharp".into(),
        name: "锋锐".into(),
        level: 2,
        max_level: 5,
        is_curse: false,
        synergy_tags: vec!["刃".into()],
    };
    EnchantView {
        tab: EnchantTab::Inscribe,
        player_xp: 120,
        display_level: 5,
        resonance: ResonanceView {
            tier: 2,
            total_power: 40,
            forbidden_unlocked: false,
            lineages: vec![LineageShare {
                id: "crystal".into(),
                label: "晶脉".into(),
                permille: 600,
                power: 24,
            }],
            catalysts: Vec::new(),
        },
        offers: vec![OfferCardView {
            route_index: 0,
            title: "锋锐路线".into(),
            xp_cost: 30,
            catalyst_name: "晶粉".into(),
            catalyst_count: 1,
            catalyst_have: 3,
            affordable: true,
            has_curse: false,
            curse_warning: None,
            locked_reason: None,
            affixes: vec![affix.clone()],
        }],
        reforge_preview: Some(ReforgePreviewView {
            mode: ReforgeMode::Imprint,
            xp_cost: 20,
            extra_cost: "1".into(),
            can_apply: true,
            reject_reason: None,
            result_affixes: Vec::new(),
        }),
        cleanse_entries: vec![CleanseEntryView {
            affix,
            cleanse_xp_refund: 12,
            cleanse_xp_cost: 0,
            extract_xp_cost: 18,
            can_cleanse: true,
            cleanse_reason: None,
            can_extract: true,
            extract_reason: None,
        }],
        ..EnchantView::default()
    }
}

/// 构造砂床铸造视图夹具。
pub fn sample_casting_view() -> CastingView {
    CastingView {
        width: 8,
        cells: vec![CastCell::Sand; 64],
        tabs: vec!["斧头".into(), "镐头".into()],
        tab: 0,
        tin: "锡 12%".into(),
        lines: vec!["可浇注".into()],
        warn: false,
        learned: true,
        ready: true,
        flow: Vec::new(),
    }
}

/// 构造蓝图与车队双页签夹具。
pub fn sample_fleet_screen() -> FleetScreen {
    FleetScreen::new(
        (1280.0, 720.0),
        vec![BlueprintCard {
            id: "scout".into(),
            name: "侦察艇".into(),
            category: BlueprintCategory::Air,
            size: [6, 3, 8],
            total_blocks: 42,
            parts: vec![BlueprintPartItem {
                key: "hull".into(),
                label: "艇壳".into(),
                need: 12,
                have: 12,
            }],
        }],
        vec![DockRow {
            number: 1,
            name: "一号停机坪".into(),
            pos: [0, 64, 0],
            powered: true,
        }],
        vec![FleetRow {
            id: 1,
            label: "一号艇".into(),
            category: BlueprintCategory::Air,
            pos: [4, 70, 8],
            docked: true,
            driving: false,
            asleep: false,
            low_power: false,
            flood_pct: 0.0,
        }],
        true,
    )
}

/// 构造包含动力、对接灯与键帽提示的驾驶舱平视 HUD 夹具。
pub fn sample_vehicle_hud() -> VehicleHudModel {
    VehicleHudModel {
        mode: VehicleMode::Plane,
        speed: 24.0,
        height: Some(120.0),
        power_pct: Some(75),
        dock: DockLights {
            loads: true,
            power: true,
            ..DockLights::default()
        },
        key_prompts: vec![VehicleKeyPrompt {
            key: "W".into(),
            label: "推进".into(),
        }],
        show_key_prompts: true,
        ..VehicleHudModel::default()
    }
}
