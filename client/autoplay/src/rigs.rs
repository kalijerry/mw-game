//! 模组化大机器配套布局规划与库网基础站点识别。
//!
//! 26 种大机器工位的配套需求与 `crates/mw-factory-host/src/rigs.rs` 保持一致；
//! 所有偏移和世界坐标统一使用 64 位 [`Coord`] 与 [`BlockPos`]。

use mw_world::{BlockPos, Coord};

/// 大机器需要贴邻摆放的配套模块类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RigModule {
    /// 通用控制柜（`plant_control`）。
    Control,
    /// 通用配电柜（`plant_power`）。
    Power,
    /// 机器专属工序段，值即为不带命名空间前缀的方块键。
    Stage(&'static str),
}

impl RigModule {
    /// 配套模块对应的方块/物品键（不带 `base:` 前缀）。
    pub const fn block_key(self) -> &'static str {
        match self {
            Self::Control => "plant_control",
            Self::Power => "plant_power",
            Self::Stage(name) => name,
        }
    }
}

/// 一种大机器工位及其全部必需配套模块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RigSpec {
    /// 工位方块键（不带 `base:` 前缀）。
    pub station: &'static str,
    /// 必需的配套模块列表。
    pub modules: &'static [RigModule],
}

/// 控制柜、配电柜加若干工序段。
macro_rules! stages {
    ($($name:literal),* $(,)?) => {
        &[RigModule::Control, RigModule::Power, $(RigModule::Stage($name)),*]
    };
}

/// 变压器仅需控制柜加自身工序段（不要配电柜）。
macro_rules! grid {
    ($($name:literal),* $(,)?) => {
        &[RigModule::Control, $(RigModule::Stage($name)),*]
    };
}

const fn spec(station: &'static str, modules: &'static [RigModule]) -> RigSpec {
    RigSpec { station, modules }
}

/// 全部 26 种需要配套柜的大机器工位规格。
pub const RIG_SPECS: [RigSpec; 26] = [
    spec("assembler_t5", stages!()),
    spec("assembler_t6", stages!()),
    spec("assembler_t7", stages!()),
    spec("melter_t5", stages!("melt_teemer")),
    spec(
        "caster_t5",
        stages!("cast_moulder", "cast_cooler", "cast_shaker"),
    ),
    spec("alloyer_t5", stages!("vacuum_pumps")),
    spec("crusher_t5", stages!("grind_feeder", "grind_cyclone")),
    spec("lathe_t5", stages!("tool_magazine")),
    spec(
        "press_t5",
        stages!("mill_furnace", "mill_cooling", "mill_coiler"),
    ),
    spec("wire_drawer_t5", stages!("rod_payoff", "rod_spooler")),
    spec(
        "former_t5",
        stages!("strip_uncoiler", "weld_cooler", "weld_saw"),
    ),
    spec("separator_t5", stages!("slurry_tank")),
    spec("separator_t6", stages!("slurry_tank")),
    spec("recycler_t5", stages!("scrap_conveyor", "scrap_sorter")),
    spec("bulk_furnace_t1", stages!("bulk_hopper", "bulk_tap")),
    spec("bulk_furnace_t2", stages!("bulk_hopper", "bulk_tap")),
    spec("bulk_furnace_t3", stages!("bulk_hopper", "bulk_tap")),
    spec("dense_compressor", stages!("press_pump", "seed_loader")),
    spec(
        "star_fuel_synthesizer",
        stages!("ring_injector", "fuel_canner"),
    ),
    spec("hot_medium_cooler", stages!("coolant_pump")),
    spec("bulk_drill_t1", stages!("drill_power", "drill_shaker")),
    spec("bulk_drill_t2", stages!("drill_power", "drill_shaker")),
    spec("bulk_drill_t3", stages!("drill_power", "drill_shaker")),
    spec("transformer_t5", grid!("breaker_bay")),
    spec("transformer_t6", grid!("gas_breakers")),
    spec("transformer_t7", grid!("cold_station")),
];

/// 时代 7-8 终局采集与熔炉工位配套规格（独立于 26 种基础大机器表）。
pub const ENDGAME_RIG_SPECS: [RigSpec; 3] = [
    spec("particle_collector", stages!()),
    spec(
        "star_forge_core_controller",
        stages!(
            "star_forge_ignitor",
            "star_forge_fuel_port",
            "star_forge_energy_port_t6",
            "star_forge_smelt_bay",
        ),
    ),
    spec(
        "catalyst_forge_controller",
        stages!(
            "catalyst_forge_coil_t6",
            "catalyst_forge_item_in",
            "catalyst_forge_item_out",
            "catalyst_forge_energy_port_t6",
        ),
    ),
];

/// 同层 6 邻连通的紧凑摆放偏移（先四正邻，再四角），保证与工位原点无重叠且单连通。
const LAYOUT_OFFSETS: [[Coord; 3]; 8] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, 0, 1],
    [0, 0, -1],
    [1, 0, 1],
    [-1, 0, 1],
    [1, 0, -1],
    [-1, 0, -1],
];

/// 单件配套模块的规划摆放结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RigPlacement {
    /// 方块/物品键（不带 `base:` 前缀）。
    pub item: &'static str,
    /// 模块种类。
    pub module: RigModule,
    /// 64 位世界坐标。
    pub pos: BlockPos,
}

/// 取方块或物品名里的键：去掉命名空间（如 `base:`）和朝向后缀（如 `:south`）。
pub fn strip_ns(key: &str) -> &str {
    key.split(':').nth(1).unwrap_or(key)
}

/// 查询工位名对应的配套规格；非大机器工位返回 `None`。
pub fn rig_spec(station: &str) -> Option<&'static RigSpec> {
    let key = strip_ns(station);
    RIG_SPECS
        .iter()
        .chain(ENDGAME_RIG_SPECS.iter())
        .find(|spec| spec.station == key)
}

/// 判断工位是否需要配套模块。
pub fn is_rig_station(station: &str) -> bool {
    rig_spec(station).is_some()
}

/// 判断工位是否为电网段变压器（不要配电柜）。
pub fn is_grid_station(station: &str) -> bool {
    rig_spec(station).is_some_and(|spec| !spec.modules.contains(&RigModule::Power))
}

/// 返回工位必需的配套方块键列表（不带 `base:` 前缀）。
pub fn required_module_keys(station: &str) -> Vec<&'static str> {
    rig_spec(station)
        .map(|spec| spec.modules.iter().map(|m| m.block_key()).collect())
        .unwrap_or_default()
}

/// 为位于 `origin` 的大机器工位规划全部必需配套块的 64 位坐标。
/// 非大机器工位返回 `None`。
pub fn plan_rig_layout(station: &str, origin: BlockPos) -> Option<Vec<RigPlacement>> {
    let spec = rig_spec(station)?;
    let mut out = Vec::with_capacity(spec.modules.len());
    for (idx, &module) in spec.modules.iter().enumerate() {
        let off = LAYOUT_OFFSETS[idx];
        let pos = BlockPos::new(origin.x + off[0], origin.y + off[1], origin.z + off[2]);
        out.push(RigPlacement {
            item: module.block_key(),
            module,
            pos,
        });
    }
    Some(out)
}

/// 库网基础站点方块键列表（不含 `base:` 前缀）。
pub const VAULT_BASE_STATIONS: [&str; 9] = [
    "vault_hub_core",
    "vault_rack",
    "vault_term",
    "vault_term_craft",
    "vault_term_card",
    "vault_term_fluid",
    "vault_term_feed",
    "vault_term_roster",
    "vault_term_secure",
];

/// 判断方块键是否为库网核心/盘架/端口/终端等基础站点。
pub fn is_vault_station(name: &str) -> bool {
    let key = strip_ns(name);
    matches!(
        key,
        "vault_hub_core"
            | "vault_proc_core_t1"
            | "vault_proc_core_t2"
            | "vault_proc_core_t3"
            | "vault_proc_core_t4"
            | "vault_rack"
            | "vault_bulk_core"
            | "vault_bulk_core_fluid"
            | "vault_bulk_cell"
            | "vault_port_ext"
            | "vault_port_ext_fluid"
            | "vault_port_in"
            | "vault_port_out"
            | "vault_port_feed"
            | "vault_assembler"
            | "vault_port_signal"
            | "vault_port_gate"
            | "vault_wireless_point"
    ) || key.starts_with("vault_term")
}

/// 判断方块键是否为库网终端（可交互访问）。
pub fn is_vault_terminal(name: &str) -> bool {
    let key = strip_ns(name);
    key == "vault_wireless_point" || key.starts_with("vault_term")
}

/// 判断方块键是否为库网盘架。
pub fn is_vault_rack(name: &str) -> bool {
    strip_ns(name) == "vault_rack"
}

/// 规划最小可用库网基础站点簇（控制核 + 盘架 + 终端），坐标彼此邻接无重叠。
pub fn vault_cluster_layout(origin: BlockPos) -> Vec<(&'static str, BlockPos)> {
    vec![
        ("vault_hub_core", origin),
        (
            "vault_rack",
            BlockPos::new(origin.x + 1, origin.y, origin.z),
        ),
        (
            "vault_term",
            BlockPos::new(origin.x - 1, origin.y, origin.z),
        ),
    ]
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod endgame_tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn endgame_specs_plan_without_overlap_on_64bit_coords() {
        let origins = [
            BlockPos::new(0, 64, 0),
            BlockPos::new(1_000_000_000_000, -40, -2_000_000_000_000),
        ];
        for origin in origins {
            for spec in ENDGAME_RIG_SPECS {
                assert!(is_rig_station(spec.station));
                assert!(is_rig_station(&format!("base:{}", spec.station)));
                let plan = plan_rig_layout(spec.station, origin).expect("endgame spec plans");
                assert_eq!(plan.len(), spec.modules.len());
                let mut used = BTreeSet::from([origin]);
                for p in &plan {
                    assert!(
                        used.insert(p.pos),
                        "{} overlapped {:?}",
                        spec.station,
                        p.pos
                    );
                }
            }
        }
        assert!(required_module_keys("particle_collector").contains(&"plant_control"));
        assert!(required_module_keys("star_forge_core_controller").contains(&"star_forge_ignitor"));
        assert!(
            required_module_keys("catalyst_forge_controller").contains(&"catalyst_forge_coil_t6")
        );
    }
}
