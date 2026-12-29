//! 下雪时地面慢慢积起 1–8 层可叠加薄雪。只依赖世界和方块属性，单机与服务端共用。
//!
//! 每过 [`SNOW_STEP_MS`]，轮到的区块柱（每 [`PERIOD`] 步一次，各柱错开）按种子抽 [`BATCH`]
//! 列；那一列最高的方块是整格实心、上面是空气、且所在处下雪时，在上面放一层
//! [`SNOW_LAYER`]。若已登记 `base:snow_layer_2`..`base:snow_layer_7` 与满格 [`SNOW_BLOCK`]，
//! 继续降水会逐层叠加到 8 层（等价雪块）；否则保持单层。没有降水或光照足够强时由
//! [`snowmelt`] / [`snowmelt_with_light`] 分批逐层化掉（每个区块柱每 [`MELT_PERIOD`] 步一次）。

use crate::support::supports;
use crate::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, Precipitation, AIR, CHUNK_SIZE,
};
use mw_coord::{coord, hash_bits, Coord};
use std::collections::BTreeMap;

/// 薄雪层的方块名（第 1 层）。
pub const SNOW_LAYER: &str = "base:snow_layer";
/// 满 8 层等价的整格雪块方块名。
pub const SNOW_BLOCK: &str = "base:snow";
/// 最大可叠加雪层数。
pub const MAX_SNOW_LAYERS: u8 = 8;
/// 触发薄雪渐融的方块光门槛。
pub const SNOW_MELT_LIGHT: u8 = 12;
/// 1–8 层雪对应的稳定方块名（满 8 层等价雪块）。
pub const SNOW_LAYER_NAMES: [&str; 8] = [
    SNOW_LAYER,
    "base:snow_layer_2",
    "base:snow_layer_3",
    "base:snow_layer_4",
    "base:snow_layer_5",
    "base:snow_layer_6",
    "base:snow_layer_7",
    SNOW_BLOCK,
];
/// 两次铺雪之间的游戏毫秒。
pub const SNOW_STEP_MS: u64 = 1_000;
/// 一次推进最多补几步。
const CATCH_UP: u64 = 10;
/// 一个区块柱隔多少步轮到一次。
const PERIOD: u64 = 16;
/// 轮到时抽多少列。
const BATCH: u64 = 8;
/// 化雪比积雪慢：一个区块柱隔多少步轮到一次。
const MELT_PERIOD: u64 = 48;

/// 时钟从 `from_ms` 走到 `to_ms` 时该结算的步序号。
pub fn snow_steps(from_ms: u64, to_ms: u64) -> std::ops::Range<u64> {
    let end = to_ms / SNOW_STEP_MS + 1;
    let start = (from_ms / SNOW_STEP_MS + 1).max(end.saturating_sub(CATCH_UP));
    start.min(end)..end
}

/// 查询方块对应的雪层厚度（1..=8）；非雪层或雪块返回 `None`。
pub fn snow_layer_count(registry: &dyn BlockRegistry, id: BlockId) -> Option<u8> {
    let name = registry.def(id)?.name.as_str();
    SNOW_LAYER_NAMES
        .iter()
        .position(|&n| n == name)
        .map(|i| i as u8 + 1)
}

/// 查询指定层数（1..=8）对应的方块编号。
pub fn snow_layer_block(registry: &dyn BlockRegistry, layers: u8) -> Option<BlockId> {
    if !(1..=MAX_SNOW_LAYERS).contains(&layers) {
        return None;
    }
    registry.lookup(SNOW_LAYER_NAMES[usize::from(layers - 1)])
}

/// 将当前雪层叠加一层（1→2→…→8）；已满 8 层或目标层未登记返回 `None`。
pub fn stack_snow_block(registry: &dyn BlockRegistry, current: BlockId) -> Option<BlockId> {
    let layers = snow_layer_count(registry, current)?;
    if layers >= MAX_SNOW_LAYERS {
        return None;
    }
    snow_layer_block(registry, layers + 1)
}

/// 将当前雪层融化/剥离一层（8→7→…→1→空气）；未登记低层时直接回退空气。
pub fn unstack_snow_block(registry: &dyn BlockRegistry, current: BlockId) -> Option<BlockId> {
    let layers = snow_layer_count(registry, current)?;
    if layers <= 1 {
        return Some(AIR);
    }
    Some(snow_layer_block(registry, layers - 1).unwrap_or(AIR))
}

/// 采集雪层时掉落的薄雪件数：需铲子采集，满 8 层等价一整块雪。
pub const fn snow_layer_drop_count(layers: u8, with_shovel: bool) -> u8 {
    if !with_shovel {
        return 0;
    }
    if layers > MAX_SNOW_LAYERS {
        MAX_SNOW_LAYERS
    } else {
        layers
    }
}

/// 第 `step` 步要铺雪的格子与方块。`chunks` 是已加载的区块，`kind` 回答一列所在地区下什么。
pub fn snowfall(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
    kind: impl Fn(Coord, Coord) -> Precipitation,
) -> Vec<(BlockPos, BlockId)> {
    let Some(layer) = registry.lookup(SNOW_LAYER) else {
        return Vec::new();
    };
    let mut cells = Vec::new();
    for (x, z, low, high) in draws(seed, step, chunks, PERIOD) {
        let here = kind(x, z);
        if here == Precipitation::None {
            continue;
        }
        let top = (low..high)
            .rev()
            .map(|y| (y, world.block(BlockPos::new(x, y, z))))
            .find(|(_, b)| *b != Some(AIR));
        let Some((y, Some(ground))) = top else {
            continue;
        };
        if here.at_height(y) != Precipitation::Snow {
            continue;
        }
        if let Some(layers) = snow_layer_count(registry, ground) {
            if layers < MAX_SNOW_LAYERS {
                if let Some(next) = stack_snow_block(registry, ground) {
                    let cell = (BlockPos::new(x, y, z), next);
                    if !cells.contains(&cell) {
                        cells.push(cell);
                    }
                }
            }
            continue;
        }
        let cell = (BlockPos::new(x, y + 1, z), layer);
        if world.block(cell.0) == Some(AIR) && supports(registry, ground) && !cells.contains(&cell)
        {
            cells.push(cell);
        }
    }
    cells
}

/// 第 `step` 步要化掉的薄雪格子（逐层减薄直至空气）。只在没有降水时调用。
pub fn snowmelt(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
) -> Vec<(BlockPos, BlockId)> {
    snowmelt_with_light(world, registry, seed, step, chunks, true, |_| 0)
}

/// 综合晴暖或方块光照（`>= SNOW_MELT_LIGHT`）逐层融化 1–7 层薄雪（不破坏自然雪块地形）。
pub fn snowmelt_with_light(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
    clear_warm: bool,
    light_at: impl Fn(BlockPos) -> u8,
) -> Vec<(BlockPos, BlockId)> {
    let mut cells = Vec::new();
    for (x, z, low, high) in draws(seed, step, chunks, MELT_PERIOD) {
        for y in low..high {
            let pos = BlockPos::new(x, y, z);
            let Some(cur) = world.block(pos) else {
                continue;
            };
            let Some(layers) = snow_layer_count(registry, cur) else {
                continue;
            };
            if layers >= MAX_SNOW_LAYERS {
                continue;
            }
            if !clear_warm && light_at(pos) < SNOW_MELT_LIGHT {
                continue;
            }
            if let Some(next) = unstack_snow_block(registry, cur) {
                let cell = (pos, next);
                if !cells.contains(&cell) {
                    cells.push(cell);
                }
            }
        }
    }
    cells
}

/// 这一步轮到的区块柱里抽出的列：`(x, z, 已加载的最低 y, 最高 y 之上)`。
fn draws(
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
    period: u64,
) -> Vec<(Coord, Coord, Coord, Coord)> {
    // 每个区块柱已加载的最高与最低区块。
    let mut columns: BTreeMap<(Coord, Coord), (Coord, Coord)> = BTreeMap::new();
    for c in chunks {
        let span = columns.entry((c.x, c.z)).or_insert((c.y, c.y));
        *span = (span.0.min(c.y), span.1.max(c.y));
    }
    let size = coord(CHUNK_SIZE);
    let mut out = Vec::new();
    for ((cx, cz), (low, high)) in columns {
        let column = mix(seed ^ mix(u64::from(hash_bits(cx)) << 32 | u64::from(hash_bits(cz))));
        if column.wrapping_add(step) % period != 0 {
            continue;
        }
        for draw in 0..BATCH {
            let h = mix(column ^ mix(step * BATCH + draw));
            let x = cx * size + (h % size as u64) as Coord;
            let z = cz * size + ((h >> 32) % size as u64) as Coord;
            out.push((x, z, low * size, (high + 1) * size));
        }
    }
    out
}

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests;
