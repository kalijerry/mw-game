//! 催化熔炉与恒星熔炉（熔星炉）的来源登记与结构布局常量。
//!
//! - 催化熔炉炼法与 `crates/mw-mod-endgame-site/src/catalyst_smelts.rs` 一致；
//! - 小型催化熔炉结构与 `crates/mw-structure/src/catalyst_forge_blueprint.rs` 一致；
//! - 熔星炉熔炼舱炼法与 `crates/mw-mod-endgame-site/src/star_forge_ids.rs` 一致；
//! - 熔星炉端口偏移与 `crates/mw-structure/data/star_forge.txt` 一致（朝北默认方向）。

use crate::know::{How, Way};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 催化合金锭物品键。
pub const CATALYST_ALLOY_INGOT: &str = "catalyst_alloy_ingot";
/// 星熔合金锭物品键。
pub const STELLAR_ALLOY_INGOT: &str = "stellar_alloy_ingot";
/// 催化熔炉控制器方块键。
pub const CATALYST_FORGE_CONTROLLER: &str = "catalyst_forge_controller";
/// 催化熔炉外壳方块键。
pub const CATALYST_FORGE_SHELL: &str = "catalyst_forge_shell";
/// 催化熔炉六档线圈方块键。
pub const CATALYST_FORGE_COIL_T6: &str = "catalyst_forge_coil_t6";
/// 催化熔炉七档线圈方块键。
pub const CATALYST_FORGE_COIL_T7: &str = "catalyst_forge_coil_t7";
/// 催化熔炉六档能量口方块键。
pub const CATALYST_FORGE_ENERGY_PORT_T6: &str = "catalyst_forge_energy_port_t6";
/// 催化熔炉物品入口方块键。
pub const CATALYST_FORGE_ITEM_IN: &str = "catalyst_forge_item_in";
/// 催化熔炉物品出口方块键。
pub const CATALYST_FORGE_ITEM_OUT: &str = "catalyst_forge_item_out";
/// 催化熔炉催化液入口方块键。
pub const CATALYST_FORGE_FLUID_IN: &str = "catalyst_forge_catalyst_in";
/// 催化熔炉残液出口方块键。
pub const CATALYST_FORGE_RESIDUE_OUT: &str = "catalyst_forge_residue_out";

/// 恒星熔炉（熔星炉）核心控制器方块键。
pub const STAR_FORGE_CONTROLLER: &str = "star_forge_core_controller";
/// 熔星炉燃料口方块键。
pub const STAR_FORGE_FUEL_PORT: &str = "star_forge_fuel_port";
/// 熔星炉物品入口方块键。
pub const STAR_FORGE_ITEM_IN: &str = "star_forge_item_in";
/// 熔星炉热锭出口方块键。
pub const STAR_FORGE_HOT_OUT: &str = "star_forge_hot_out";
/// 熔星炉熔炼舱方块键。
pub const STAR_FORGE_SMELT_BAY: &str = "star_forge_smelt_bay";

/// 催化熔炉配方标识（六档普通催化合金）。
pub const CATALYST_ALLOY_ID: &str = "catalyst:alloy_t6";
/// 催化熔炉配方标识（六档致密镍核扩容催化合金）。
pub const CATALYST_ALLOY_DENSE_ID: &str = "catalyst:alloy_dense_t6";
/// 催化熔炉配方标识（七档星熔合金）。
pub const CATALYST_STELLAR_ID: &str = "catalyst:stellar_t7";
/// 熔星炉熔炼舱配方标识（催化合金锭重熔为星熔合金锭）。
pub const STAR_FORGE_STELLAR_ID: &str = "star_forge:smelt:stellar_alloy_ingot";

/// 催化熔炉单批游戏秒数（与 `demand_work::SMELT_MS = 20_000` 一致）。
pub const CATALYST_SMELT_SECS: f64 = 20.0;
/// 催化熔炉单批消耗催化液（毫升，与 `demand_work::SMELT_ML = 1_000` 一致）。
pub const CATALYST_FLUID_ML: u32 = 1_000;
/// 熔星炉单批游戏秒数（与 `star_forge_ids::BATCH_MS = 10_000` 一致）。
pub const STAR_FORGE_SMELT_SECS: f64 = 10.0;
/// 熔星炉熄火再点火基础燃料份数（与 `mw_endgame::star_core::IGNITE_FUEL` 一致）。
pub const STAR_FORGE_IGNITE_FUEL: u32 = 100;
/// 熔星炉 1 档燃烧下单个熔炼舱并行批数（`Bay::Smelt.parallel(1, default)`）。
pub const STAR_FORGE_SMELT_PARALLEL: u32 = 4;
/// 熔星炉整机蓝图格数（按 `boxlist.rs` 镜像去重展开 `star_forge.txt`，含控制器，不含旋转斜环；
/// 跳过 `@controller` 后为 104,596）。
pub const STAR_FORGE_BLUEPRINT_BLOCKS: u64 = 104_597;
/// 熔星炉 1 档下每 1 毫秒向累加器增加的量（`10 * 1^2 * 100`）。
const STAR_FORGE_RATE_L1: u64 = 1_000;
/// 熔星炉燃料累加器除数（与 `mw_endgame::star_core::DIVISOR` 一致）。
const STAR_FORGE_FUEL_DIVISOR: u64 = 6_000_000;

/// 熔星炉朝北默认方向下的关键口与首个熔炼舱相对控制器偏移。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StarForgePorts {
    /// 燃料口 `@fuel_port`。
    pub fuel_port: BlockPos,
    /// 物品入口 `@item_in`。
    pub item_in: BlockPos,
    /// 热锭出口 `@hot_out`。
    pub hot_out: BlockPos,
    /// 两个能量口 `@energy_port`。
    pub energy_ports: [BlockPos; 2],
    /// 六个可选熔炼舱位 `@bay`。
    pub bays: [BlockPos; 6],
}

/// 构造催化熔炉的三条核心炼法（六档催化合金 ×2、七档星熔合金 ×1）。
pub fn catalyst_smelt_ways() -> Vec<(&'static str, Way)> {
    vec![
        (
            CATALYST_ALLOY_INGOT,
            Way {
                how: How::Machine(CATALYST_FORGE_CONTROLLER.into(), CATALYST_ALLOY_ID.into()),
                inputs: vec![
                    ("ingot_tungsten".into(), 4),
                    ("ingot_titanium".into(), 4),
                    ("ingot_nickel".into(), 2),
                    ("catalyst_fluid_t6".into(), CATALYST_FLUID_ML),
                ],
                out: 8,
                secs: CATALYST_SMELT_SECS,
            },
        ),
        (
            CATALYST_ALLOY_INGOT,
            Way {
                how: How::Machine(
                    CATALYST_FORGE_CONTROLLER.into(),
                    CATALYST_ALLOY_DENSE_ID.into(),
                ),
                inputs: vec![
                    ("dense_core_nickel".into(), 1),
                    ("ingot_chromium".into(), 4),
                    ("ingot_steel".into(), 4),
                    ("ingot_platinum".into(), 1),
                    ("catalyst_fluid_t6".into(), CATALYST_FLUID_ML),
                ],
                out: 12,
                secs: CATALYST_SMELT_SECS,
            },
        ),
        (
            STELLAR_ALLOY_INGOT,
            Way {
                how: How::Machine(CATALYST_FORGE_CONTROLLER.into(), CATALYST_STELLAR_ID.into()),
                inputs: vec![
                    (CATALYST_ALLOY_INGOT.into(), 4),
                    ("dense_core_iron".into(), 1),
                    ("dense_core_copper".into(), 1),
                    ("dense_core_nickel".into(), 1),
                    ("ingot_platinum".into(), 2),
                    ("catalyst_fluid_t7".into(), CATALYST_FLUID_ML),
                ],
                out: 2,
                secs: CATALYST_SMELT_SECS,
            },
        ),
    ]
}

/// 构造熔星炉熔炼舱炼法：催化合金锭 1:1 重熔为星熔合金锭。
/// 单批边际燃料计为 1 份（实际冷炉另需 [`STAR_FORGE_IGNITE_FUEL`] 份点火，见 [`star_forge_fuel_needed`]）。
pub fn star_forge_smelt_way() -> Way {
    Way {
        how: How::Machine(STAR_FORGE_CONTROLLER.into(), STAR_FORGE_STELLAR_ID.into()),
        inputs: vec![
            (CATALYST_ALLOY_INGOT.into(), 1),
            (super::STAR_CORE_FUEL.into(), 1),
        ],
        out: 1,
        secs: STAR_FORGE_SMELT_SECS,
    }
}

/// 判断做法是否属于催化熔炉（输入含催化液流体，供 `fluid::filter_solid_inputs` 跳过流体键）。
pub(crate) fn is_catalyst_forge_way(w: &Way) -> bool {
    matches!(
        &w.how,
        How::Machine(station, _) if station == CATALYST_FORGE_CONTROLLER
    )
}

/// 将催化熔炉与熔星炉路线登记进物品来源表。
pub(crate) fn ways(ways: &mut BTreeMap<String, Vec<Way>>) {
    for (out, way) in catalyst_smelt_ways() {
        ways.entry(out.into()).or_default().push(way);
    }
    ways.entry(STELLAR_ALLOY_INGOT.into())
        .or_default()
        .push(star_forge_smelt_way());
}

/// 返回小型催化熔炉 12 格蓝图的逐格摆放顺序（相对控制器坐标均为 64 位 [`Coord`]）。
/// 顺序保证每格落位时已有相邻支撑面（底层 3 格踩地，其余依次贴靠已摆方块），无需临时垫石。
pub fn catalyst_forge_layout(controller: BlockPos, coil_tier: u8) -> Vec<(&'static str, BlockPos)> {
    let coil = if coil_tier >= 7 {
        CATALYST_FORGE_COIL_T7
    } else {
        CATALYST_FORGE_COIL_T6
    };
    let parts = [
        ([0, -1, 0], CATALYST_FORGE_ENERGY_PORT_T6),
        ([0, -1, 1], CATALYST_FORGE_FLUID_IN),
        ([0, -1, -1], CATALYST_FORGE_RESIDUE_OUT),
        ([0, 0, -1], CATALYST_FORGE_SHELL),
        ([0, 0, 0], CATALYST_FORGE_CONTROLLER),
        ([-1, 0, 0], CATALYST_FORGE_ITEM_IN),
        ([1, 0, 0], CATALYST_FORGE_ITEM_OUT),
        ([-1, 0, -1], CATALYST_FORGE_SHELL),
        ([1, 0, -1], CATALYST_FORGE_SHELL),
        ([-1, 0, 1], CATALYST_FORGE_SHELL),
        ([1, 0, 1], CATALYST_FORGE_SHELL),
        ([0, 1, 0], coil),
    ];
    parts
        .into_iter()
        .map(|(off, key)| (key, controller.offset(off)))
        .collect()
}

/// 返回熔星炉在朝北默认方向下的关键端口与舱位世界坐标（64 位）。
pub fn star_forge_smelt_ports(controller: BlockPos) -> StarForgePorts {
    StarForgePorts {
        fuel_port: controller.offset([-11, 0, -2]),
        item_in: controller.offset([-3, 0, -2]),
        hot_out: controller.offset([3, 0, -2]),
        energy_ports: [
            controller.offset([9, 0, -2]),
            controller.offset([11, 0, -2]),
        ],
        bays: [
            controller.offset([-5, 0, -4]),
            controller.offset([-3, 0, -4]),
            controller.offset([-1, 0, -4]),
            controller.offset([1, 0, -4]),
            controller.offset([3, 0, -4]),
            controller.offset([5, 0, -4]),
        ],
    }
}

/// 计算 1 档燃烧下以单熔炼舱（并行 4 批）烧完 `ingots` 锭所需的星核燃料份数（向上取整）。
pub const fn star_forge_fuel_needed(ingots: u32, lit: bool) -> u32 {
    let waves = ingots.div_ceil(STAR_FORGE_SMELT_PARALLEL);
    let run_ms = waves as u64 * (STAR_FORGE_SMELT_SECS as u64) * 1_000;
    let burn = (run_ms * STAR_FORGE_RATE_L1).div_ceil(STAR_FORGE_FUEL_DIVISOR) as u32;
    if lit {
        burn
    } else {
        STAR_FORGE_IGNITE_FUEL + burn
    }
}

mod run;
#[cfg(test)]
mod tests;
