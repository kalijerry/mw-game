//! 雷暴落雷、避雷针引雷（128 格优先、15 强度短暂信号与清除周边铜氧化层）及受雷转化规则。
//!
//! 所有随机性只来自世界种子与步序号，世界坐标统一使用 64 位 [`Coord`]。

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::fire::{ignite_at, mix, IgniteSource};
use crate::world::BlockAccess;
use mw_coord::{coord, hash_bits, Coord};
use std::collections::BTreeMap;

mod rod;
use rod::collect_deoxidize;
pub use rod::{copper_deoxidize_name, find_nearest_rod, RodPulses};

/// 避雷针方块名。
pub const LIGHTNING_ROD_BLOCK: &str = "base:lightning_rod";
/// 避雷针引雷最大水平/三维半径（格）。
pub const LIGHTNING_ROD_RADIUS: Coord = 128;
/// 避雷针被击中时的信号输出强度。
pub const LIGHTNING_ROD_SIGNAL: u8 = 15;
/// 避雷针被击中后信号持续的游戏毫秒数。
pub const LIGHTNING_ROD_PULSE_MS: u64 = 400;
/// 雷击清除铜氧化层的范围半径（格）。
pub const LIGHTNING_COPPER_RADIUS: Coord = 3;
/// 雷击对实体的基础雷伤点数。
pub const LIGHTNING_DAMAGE: u32 = 5;
/// 两次雷暴判定之间的游戏毫秒。
pub const LIGHTNING_STEP_MS: u64 = 1_000;
/// 单次推进最多补几步。
const CATCH_UP: u64 = 10;

/// 特定生物受雷后的转化目标（纯底座通用标识）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightningTransform {
    /// 不发生转化。
    None,
    /// 自爆类生物充能强化（`base:spark_burst`）。
    ChargedBurst,
    /// 驯化/野生獠牙猪类受雷变异（`base:ridge_boar`）。
    ChargedBoar,
    /// 游荡人形受雷转为秘术形态（`base:wanderer`）。
    ArcaneWanderer,
}

/// 查询生物种类标识受雷后的转化规则。
pub fn lightning_transform_for(mob_kind: &str) -> LightningTransform {
    match mob_kind {
        "base:spark_burst" => LightningTransform::ChargedBurst,
        "base:ridge_boar" => LightningTransform::ChargedBoar,
        "base:wanderer" | "base:mob_wanderer" => LightningTransform::ArcaneWanderer,
        _ => LightningTransform::None,
    }
}

/// 雷暴落雷判定上下文。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThunderCtx {
    /// 当前是否处于雷暴天气（`base:thunder`）。
    pub thunder: bool,
    /// 命中非避雷针地面时是否允许引燃（受 `doFireTick` 门控）。
    pub do_fire_tick: bool,
    /// 每个区块柱每步的落雷概率分母（例如 100 表示 1% 概率，1 表示必落）。
    pub chance_den: u64,
}

impl Default for ThunderCtx {
    fn default() -> Self {
        Self {
            thunder: false,
            do_fire_tick: true,
            chance_den: 100,
        }
    }
}

/// 一次确定的雷击结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LightningStrike {
    /// 实际落雷格（引雷时为避雷针正上方一格）。
    pub pos: BlockPos,
    /// 若被避雷针吸引，记录避雷针坐标。
    pub rod: Option<BlockPos>,
    /// 避雷针信号输出强度（引雷为 15，未引雷为 0）。
    pub signal_strength: u8,
    /// 信号脉冲持续游戏毫秒（未引雷为 0）。
    pub pulse_ms: u64,
    /// 雷击引燃的火焰写入。
    pub ignite: Option<(BlockPos, BlockId)>,
    /// 避雷针周边被清除一层氧化层的铜方块写入。
    pub deoxidize: Vec<(BlockPos, BlockId)>,
}

/// 时钟从 `from_ms` 推进到 `to_ms` 时需结算的雷暴步序号（带补算上限）。
pub fn thunder_steps(from_ms: u64, to_ms: u64) -> std::ops::Range<u64> {
    let end = to_ms / LIGHTNING_STEP_MS + 1;
    let start = (from_ms / LIGHTNING_STEP_MS + 1).max(end.saturating_sub(CATCH_UP));
    start.min(end)..end
}

/// 在指定目标列上解析一次落雷：优先被 128 格内避雷针吸引，否则落地并按门控引燃。
pub fn resolve_lightning(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    target: BlockPos,
    chunks: &[ChunkPos],
    do_fire_tick: bool,
) -> LightningStrike {
    if let Some(rod) = find_nearest_rod(world, reg, target, chunks) {
        return LightningStrike {
            pos: rod.neighbor(Face::PosY),
            rod: Some(rod),
            signal_strength: LIGHTNING_ROD_SIGNAL,
            pulse_ms: LIGHTNING_ROD_PULSE_MS,
            ignite: None,
            deoxidize: collect_deoxidize(world, reg, rod),
        };
    }
    let ignite = if do_fire_tick {
        ignite_at(world, reg, target, IgniteSource::Lightning)
    } else {
        None
    };
    LightningStrike {
        pos: target,
        rod: None,
        signal_strength: 0,
        pulse_ms: 0,
        ignite,
        deoxidize: Vec::new(),
    }
}

/// 按种子与步序号在雷暴天气下判定最多一次确定性落雷。
pub fn thunder_strike(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    chunks: &[ChunkPos],
    ctx: ThunderCtx,
) -> Option<LightningStrike> {
    if !ctx.thunder || chunks.is_empty() || ctx.chance_den == 0 {
        return None;
    }
    let mut columns: BTreeMap<(Coord, Coord), (Coord, Coord)> = BTreeMap::new();
    for &c in chunks {
        let span = columns.entry((c.x, c.z)).or_insert((c.y, c.y));
        *span = (span.0.min(c.y), span.1.max(c.y));
    }
    let size = coord(CHUNK_SIZE);
    for ((cx, cz), (low, high)) in columns {
        let col = mix(seed ^ mix(u64::from(hash_bits(cx)) << 32 | u64::from(hash_bits(cz))));
        let h = mix(col ^ mix(step));
        if h % ctx.chance_den != 0 {
            continue;
        }
        let x = cx * size + ((h >> 16) % size as u64) as Coord;
        let z = cz * size + ((h >> 32) % size as u64) as Coord;
        let top = (low * size..(high + 1) * size)
            .rev()
            .map(|y| (y, world.block(BlockPos::new(x, y, z))))
            .find(|(_, b)| matches!(b, Some(id) if *id != AIR));
        let target = match top {
            Some((y, _)) => BlockPos::new(x, y + 1, z),
            None => continue,
        };
        return Some(resolve_lightning(
            world,
            reg,
            target,
            chunks,
            ctx.do_fire_tick,
        ));
    }
    None
}
