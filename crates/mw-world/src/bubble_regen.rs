//! 冰道水流物品物流与可再生刷块/脱水转化规则（纯底座）。
//!
//! 仅依赖 [`BlockAccess`]、[`BlockRegistry`] 与 64 位 [`Coord`]，无墙钟、无自建线程。
//! - **冰道滑移与拦水件**：区分普通冰、浮冰与蓝冰的滑移惯性保留系数；告示牌、压力板、
//!   栅栏门与按钮可截断水流但不阻挡滑行物品。
//! - **可再生刷块**：熔岩遇水生成黑曜石/石头/圆石；熔岩流经魂土系上方且邻接蓝冰生成玄武岩；
//!   水源水平邻接蓝冰凝结为脆冰；泥巴下方隔一格有滴水石锥时脱水转化为粘土。

use crate::block::{BlockId, BlockRegistry};
use crate::bubble_logistics::{checked_shift, is_lava, is_water_source};
use crate::coords::{BlockPos, Coord};
use crate::fire::is_soul_base;
use crate::frost::ICE_BLOCK;
use crate::world::BlockAccess;

/// 浮冰方块名。
pub const PACKED_ICE_BLOCK: &str = "base:packed_ice";
/// 蓝冰方块名。
pub const BLUE_ICE_BLOCK: &str = "base:blue_ice";
/// 脆冰方块名。
pub const BRITTLE_ICE_BLOCK: &str = "base:brittle_ice";
/// 圆石方块名。
pub const COBBLESTONE_BLOCK: &str = "base:cobblestone";
/// 石头方块名。
pub const STONE_BLOCK: &str = "base:stone";
/// 黑曜石方块名。
pub const OBSIDIAN_BLOCK: &str = "base:obsidian";
/// 玄武岩方块名。
pub const BASALT_BLOCK: &str = "base:basalt";
/// 泥巴方块名。
pub const MUD_BLOCK: &str = "base:mud";
/// 粘土方块名。
pub const CLAY_BLOCK: &str = "base:clay";
/// 滴水石锥方块名。
pub const DRIPSTONE_SPIKE_BLOCK: &str = "base:dripstone_spike";

/// 水平四方向偏移（64 位安全增量）。
const HORIZONTAL: [(Coord, Coord); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// 普通地面每秒水平阻尼系数。
pub const GROUND_SLIP_DRAG: f32 = 8.0;
/// 普通冰面每秒水平阻尼系数（约保留 98% 滑行惯性）。
pub const ICE_SLIP_DRAG: f32 = 0.25;
/// 浮冰表面每秒水平阻尼系数。
pub const PACKED_ICE_SLIP_DRAG: f32 = 0.12;
/// 蓝冰表面每秒水平阻尼系数（极低摩擦，高速物流通道）。
pub const BLUE_ICE_SLIP_DRAG: f32 = 0.04;
/// 水流推动滑行物品趋近流向速度的加速率（1/秒）。
pub const ITEM_FLOW_ACCEL: f32 = 4.0;

/// 可再生刷块/凝结判定产出的目标方块类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegenProduct {
    /// 黑曜石（熔岩源遇水）。
    Obsidian,
    /// 石头（熔岩自上落入水）。
    Stone,
    /// 圆石（流动熔岩水平遇水）。
    Cobblestone,
    /// 玄武岩（熔岩位于魂土系上方且邻接蓝冰）。
    Basalt,
    /// 脆冰（水源水平邻接蓝冰）。
    BrittleIce,
}

impl RegenProduct {
    /// 返回目标方块对应的稳定注册名。
    pub const fn block_name(self) -> &'static str {
        match self {
            Self::Obsidian => OBSIDIAN_BLOCK,
            Self::Stone => STONE_BLOCK,
            Self::Cobblestone => COBBLESTONE_BLOCK,
            Self::Basalt => BASALT_BLOCK,
            Self::BrittleIce => BRITTLE_ICE_BLOCK,
        }
    }
}

/// 根据脚下方块名称返回水平滑移阻尼系数（1/秒），值越小滑行惯性越强。
pub fn ice_slip_drag(reg: &dyn BlockRegistry, ground: BlockId) -> f32 {
    match reg.def(ground).map(|d| d.name.as_str()) {
        Some(BLUE_ICE_BLOCK) => BLUE_ICE_SLIP_DRAG,
        Some(PACKED_ICE_BLOCK) => PACKED_ICE_SLIP_DRAG,
        Some(ICE_BLOCK) | Some(BRITTLE_ICE_BLOCK) => ICE_SLIP_DRAG,
        _ => GROUND_SLIP_DRAG,
    }
}

/// 判断方块是否属于“仅截断水流、不阻挡物品滑行”的物流辅件。
///
/// 覆盖告示牌（`sign`）、压力板（`pressure_plate`）、栅栏门（`fence_gate`）与按钮（`button`）。
pub fn blocks_fluid_only(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    let Some(name) = reg.def(id).map(|d| d.name.as_str()) else {
        return false;
    };
    let short = name.split_once(':').map_or(name, |(_, s)| s);
    short == "sign"
        || short.ends_with("_sign")
        || short == "pressure_plate"
        || short.ends_with("_pressure_plate")
        || short == "fence_gate"
        || short.ends_with("_fence_gate")
        || short == "button"
        || short.ends_with("_button")
}

/// 推进一步滑行物品的水平速度 `[vx, vz]`。
///
/// - 在冰面上保留高惯性（阻尼由 [`ice_slip_drag`] 决定）；
/// - 处于水流中时同时受 `flow_xz` 推动；非水流区（`flow_xz == [0.0, 0.0]`）仅受表面滑移阻尼减速。
pub fn step_ice_item_vel(vel_xz: [f32; 2], flow_xz: [f32; 2], drag: f32, dt: f32) -> [f32; 2] {
    if !dt.is_finite() || dt <= 0.0 || !drag.is_finite() {
        return vel_xz;
    }
    let has_flow = flow_xz[0].hypot(flow_xz[1]) > f32::EPSILON;
    if has_flow {
        let rate = (ITEM_FLOW_ACCEL * dt).min(1.0);
        let retain = (-drag.max(0.0) * dt).exp();
        let driven = [
            vel_xz[0] + (flow_xz[0] - vel_xz[0]) * rate,
            vel_xz[1] + (flow_xz[1] - vel_xz[1]) * rate,
        ];
        // 若物品已顺流保持比水流更快的初速度（冰道惯性冲出），按表面阻尼缓慢衰减而非强行刹到流速。
        let out_x = if vel_xz[0].abs() > flow_xz[0].abs() && vel_xz[0] * flow_xz[0] > 0.0 {
            vel_xz[0] * retain
        } else {
            driven[0]
        };
        let out_z = if vel_xz[1].abs() > flow_xz[1].abs() && vel_xz[1] * flow_xz[1] > 0.0 {
            vel_xz[1] * retain
        } else {
            driven[1]
        };
        [out_x, out_z]
    } else {
        let retain = (-drag.max(0.0) * dt).exp();
        [vel_xz[0] * retain, vel_xz[1] * retain]
    }
}

fn has_horizontal_neighbor(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    target_name: &str,
) -> bool {
    HORIZONTAL.iter().any(|&(dx, dz)| {
        checked_shift(pos, dx, 0, dz)
            .and_then(|n| world.block(n))
            .is_some_and(|id| reg.def(id).is_some_and(|d| d.name == target_name))
    })
}

fn has_horizontal_water(world: &dyn BlockAccess, reg: &dyn BlockRegistry, pos: BlockPos) -> bool {
    HORIZONTAL.iter().any(|&(dx, dz)| {
        checked_shift(pos, dx, 0, dz)
            .and_then(|n| world.block(n))
            .is_some_and(|id| reg.fluid_class(id) == Some(crate::fluid_def::FluidClass::Water))
    })
}

/// 判定 `pos` 处的流体格是否应触发可再生刷块或凝结转化。
///
/// 优先级顺序：
/// 1. 熔岩遇水：熔岩源 → 黑曜石；熔岩下方为水 → 石头；熔岩水平邻接水 → 圆石；
/// 2. 熔岩下方为魂土系且水平邻接蓝冰 → 玄武岩；
/// 3. 水源水平邻接蓝冰 → 脆冰。
pub fn fluid_regen_outcome(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<RegenProduct> {
    let here = world.block(pos)?;
    if is_lava(reg, here) {
        let info = reg.fluid(here)?;
        let below = checked_shift(pos, 0, -1, 0).and_then(|p| world.block(p));
        let below_is_water = below
            .is_some_and(|id| reg.fluid_class(id) == Some(crate::fluid_def::FluidClass::Water));
        let side_water = has_horizontal_water(world, reg, pos);
        if below_is_water || side_water {
            if info.is_source() {
                return Some(RegenProduct::Obsidian);
            }
            if below_is_water {
                return Some(RegenProduct::Stone);
            }
            return Some(RegenProduct::Cobblestone);
        }
        let on_soul = below.is_some_and(|id| reg.def(id).is_some_and(|d| is_soul_base(&d.name)));
        if on_soul && has_horizontal_neighbor(world, reg, pos, BLUE_ICE_BLOCK) {
            return Some(RegenProduct::Basalt);
        }
        return None;
    }
    if is_water_source(reg, here) && has_horizontal_neighbor(world, reg, pos, BLUE_ICE_BLOCK) {
        return Some(RegenProduct::BrittleIce);
    }
    None
}

/// 判断 `pos` 处的泥巴是否满足脱水成粘土的条件：
/// 本格为 `base:mud`，且下方第 2 格为滴水石锥 `base:dripstone_spike`。
pub fn mud_dehydrates_to_clay(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
) -> bool {
    let Some(here) = world.block(pos) else {
        return false;
    };
    if reg.def(here).is_none_or(|d| d.name != MUD_BLOCK) {
        return false;
    }
    let Some(spike_pos) = checked_shift(pos, 0, -2, 0) else {
        return false;
    };
    world
        .block(spike_pos)
        .is_some_and(|id| reg.def(id).is_some_and(|d| d.name == DRIPSTONE_SPIKE_BLOCK))
}
