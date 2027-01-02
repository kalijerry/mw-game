//! 细雪（`base:powder_snow`）与水冰互转规则。
//!
//! 细雪允许实体陷落并冻结，穿戴轻靴可站在表面并攀降，且支持空桶舀装与倒出；
//! 水在寒冷露天且方块光较低时结冰，冰块在热光源（等级 ≥12）附近融化为水，
//! 精准采集时保留冰块本身。所有计算仅依赖世界种子、步序号与 64 位 [`Coord`]。

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{BlockPos, ChunkPos, Face};
use crate::fire::sample_columns;
use crate::fluid_def::FluidClass;
use crate::world::BlockAccess;
use std::collections::BTreeMap;

/// 细雪方块名。
pub const POWDER_SNOW_BLOCK: &str = "base:powder_snow";
/// 装有细雪的桶物品键。
pub const POWDER_SNOW_BUCKET_ITEM: &str = "powder_snow_bucket";
/// 冰块方块名。
pub const ICE_BLOCK: &str = "base:ice";
/// 水源方块名。
pub const WATER_BLOCK: &str = "base:water";
/// 冰块融化所需的热光源等级门槛。
pub const ICE_MELT_LIGHT: u8 = 12;
/// 结冰容许的最大方块光等级（高于等于此值不结冰）。
pub const WATER_FREEZE_MAX_LIGHT: u8 = 10;
/// 两次结冰/融冰判定之间的游戏毫秒。
pub const FROST_STEP_MS: u64 = 1_000;
/// 单次推进最多补几步。
const CATCH_UP: u64 = 10;
/// 每个区块柱每多少步轮到一次。
const PERIOD: u64 = 16;
/// 每次轮到抽样的列数。
const BATCH: u64 = 8;

/// 单格结冰/融冰判定所需的环境参数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrostEnv {
    /// 所在地区是否寒冷（允许结冰）。
    pub cold: bool,
    /// 该格是否露天（直见天空）。
    pub sky_exposed: bool,
    /// 该格接收到的方块光等级（0..=15）。
    pub block_light: u8,
}

/// 方块是否为细雪。
pub fn is_powder_snow(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id).is_some_and(|d| d.name == POWDER_SNOW_BLOCK)
}

/// 判断实体在细雪处是否具有可站立碰撞体。
///
/// 穿戴轻靴且位于细雪顶面之上、且未按潜行下沉时可站在细雪上。
pub const fn powder_snow_collides(
    wearing_light_boots: bool,
    sneaking: bool,
    above_surface: bool,
) -> bool {
    wearing_light_boots && !sneaking && above_surface
}

/// 判断实体在细雪内部是否可以攀升或缓降。
pub const fn powder_snow_climb(wearing_light_boots: bool) -> bool {
    wearing_light_boots
}

/// 用空桶舀装 `pos` 处的细雪：成功返回将目标格设为空气的写入。
pub fn scoop_powder_snow(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    has_empty_bucket: bool,
) -> Option<(BlockPos, BlockId)> {
    if !has_empty_bucket {
        return None;
    }
    let id = world.block(pos)?;
    is_powder_snow(reg, id).then_some((pos, AIR))
}

/// 用细雪桶向 `pos` 倒出细雪：目标须为空气，成功返回放置细雪的写入。
pub fn pour_powder_snow(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    has_powder_snow_bucket: bool,
) -> Option<(BlockPos, BlockId)> {
    if !has_powder_snow_bucket || world.block(pos) != Some(AIR) {
        return None;
    }
    reg.lookup(POWDER_SNOW_BLOCK).map(|id| (pos, id))
}

fn is_water_source(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.fluid_class(id) == Some(FluidClass::Water) && reg.fluid(id).is_none_or(|f| f.level == 8)
}

fn has_non_water_edge(world: &dyn BlockAccess, reg: &dyn BlockRegistry, pos: BlockPos) -> bool {
    [Face::PosX, Face::NegX, Face::PosZ, Face::NegZ]
        .iter()
        .any(|&f| {
            world
                .block(pos.neighbor(f))
                .is_some_and(|b| !is_water_source(reg, b))
        })
}

/// 判断 `pos` 处的水源在当前环境下是否应当结冰。
pub fn can_freeze_water(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    env: FrostEnv,
) -> bool {
    if !env.cold || !env.sky_exposed || env.block_light >= WATER_FREEZE_MAX_LIGHT {
        return false;
    }
    let Some(id) = world.block(pos) else {
        return false;
    };
    is_water_source(reg, id)
        && world.block(pos.neighbor(Face::PosY)) == Some(AIR)
        && has_non_water_edge(world, reg, pos)
}

/// 判断 `id` 处的冰块在 `block_light` 下是否应当融化为水。
pub fn should_melt_ice(reg: &dyn BlockRegistry, id: BlockId, block_light: u8) -> bool {
    block_light >= ICE_MELT_LIGHT && reg.def(id).is_some_and(|d| d.name == ICE_BLOCK)
}

/// 冰块被破坏后的格内替换方块：精准采集保留冰块自身（返回 `None` 供掉落冰块），否则化成水。
pub fn ice_break_replacement(
    reg: &dyn BlockRegistry,
    id: BlockId,
    silk_touch: bool,
) -> Option<BlockId> {
    if silk_touch {
        return None;
    }
    if reg.def(id).is_some_and(|d| d.name == ICE_BLOCK) {
        reg.lookup(WATER_BLOCK)
    } else {
        None
    }
}

/// 时钟从 `from_ms` 推进到 `to_ms` 时需结算的霜冻步序号（带补算上限）。
pub fn frost_steps(from_ms: u64, to_ms: u64) -> std::ops::Range<u64> {
    let end = to_ms / FROST_STEP_MS + 1;
    let start = (from_ms / FROST_STEP_MS + 1).max(end.saturating_sub(CATCH_UP));
    start.min(end)..end
}

/// 执行第 `step` 步结冰与融冰判定，产出确定的方块写入列表。
pub fn frost_step(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
    env_at: impl Fn(BlockPos) -> FrostEnv,
) -> Vec<(BlockPos, BlockId)> {
    let ice = reg.lookup(ICE_BLOCK);
    let water = reg.lookup(WATER_BLOCK);
    if ice.is_none() && water.is_none() {
        return Vec::new();
    }
    let mut out: BTreeMap<BlockPos, BlockId> = BTreeMap::new();
    for (x, z, low, high) in sample_columns(seed, step, chunks, PERIOD, BATCH) {
        for y in low..high {
            let pos = BlockPos::new(x, y, z);
            let Some(id) = world.block(pos) else {
                continue;
            };
            let maybe_freeze = ice.is_some()
                && is_water_source(reg, id)
                && world.block(pos.neighbor(Face::PosY)) == Some(AIR)
                && has_non_water_edge(world, reg, pos);
            let maybe_melt = water.is_some() && reg.def(id).is_some_and(|d| d.name == ICE_BLOCK);
            if !maybe_freeze && !maybe_melt {
                continue;
            }
            let env = env_at(pos);
            if maybe_freeze {
                if let Some(ice_id) = ice {
                    if can_freeze_water(world, reg, pos, env) {
                        out.insert(pos, ice_id);
                        continue;
                    }
                }
            }
            if maybe_melt {
                if let Some(water_id) = water {
                    if should_melt_ice(reg, id, env.block_light) {
                        out.insert(pos, water_id);
                    }
                }
            }
        }
    }
    out.into_iter().collect()
}
