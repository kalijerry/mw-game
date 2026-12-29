//! 确定性随机刻调度器：基于整数游戏毫秒与坐标哈希分片推进，零墙钟与零线程依赖。
//!
//! 仅对已载入且在模拟范围内的区块进行有界采样；区块数超过 [`MAX_RANDOM_TICK_CHUNKS`]
//! 时按步号确定性轮转窗口，确保单步预算严格有界。

use crate::cells::{Cells, Pos};
use mw_runtime::{Reader, Writer};
use mw_world::{coord, hash_bits, BlockPos, Coord, CHUNK_SIZE};
use std::collections::BTreeSet;

/// 随机刻固定步长（游戏毫秒，20 Hz）。
pub const RANDOM_TICK_STEP_MS: u64 = 50;
/// 默认每步每区块采样格数（对应 `randomTickSpeed`）。
pub const DEFAULT_RANDOM_TICK_SPEED: u32 = 3;
/// `randomTickSpeed` 上限，避免单步采样失控。
pub const MAX_RANDOM_TICK_SPEED: u32 = 64;
/// 单次调度最多补算的随机刻步数。
pub const MAX_RANDOM_TICK_STEPS: u32 = 4;
/// 每个随机刻步最多采样的活跃区块数（超过时按步号轮转）。
pub const MAX_RANDOM_TICK_CHUNKS: usize = 64;
/// 随机刻状态段的可选标记字节（与流体、树叶、堆肥桶标记互不冲突）。
pub(crate) const RANDOM_TICK_TAG: u8 = 0xFA;

/// 确定性随机刻状态（步数、速率与世界种子）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RandomTickState {
    pub(crate) steps: u64,
    pub(crate) speed: u32,
    pub(crate) seed: u64,
}

impl Default for RandomTickState {
    fn default() -> Self {
        Self {
            steps: 0,
            speed: DEFAULT_RANDOM_TICK_SPEED,
            seed: 0,
        }
    }
}

impl RandomTickState {
    /// 以指定世界起始毫秒创建（此前步数视作已完成，不产生补算欠时）。
    pub fn at(now_ms: u64) -> Self {
        Self {
            steps: now_ms / RANDOM_TICK_STEP_MS,
            ..Self::default()
        }
    }

    /// 是否处于默认空状态（此时不写入扩展存档段，保持空存档 36 字节兼容）。
    pub(crate) fn is_default(&self) -> bool {
        self.steps == 0 && self.speed == DEFAULT_RANDOM_TICK_SPEED && self.seed == 0
    }

    /// 跳过停放期间的步数，不产生补算欠时。
    pub(crate) fn skip_to(&mut self, now_ms: u64) {
        self.steps = self.steps.max(now_ms / RANDOM_TICK_STEP_MS);
    }

    /// 设置随机刻速率（夹到 `0..=MAX_RANDOM_TICK_SPEED`，`0` 表示暂停自然随机刻）。
    pub fn set_speed(&mut self, speed: u32) {
        self.speed = speed.min(MAX_RANDOM_TICK_SPEED);
    }

    /// 当前随机刻速率（`randomTickSpeed`）。
    pub fn speed(&self) -> u32 {
        self.speed
    }

    /// 设置随机刻世界种子。
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed;
    }

    /// 当前已推进的随机刻步数。
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// 编码可选段（仅非默认状态时写入）。
    pub(crate) fn encode(&self, w: &mut Writer) {
        if self.is_default() {
            return;
        }
        w.u8(RANDOM_TICK_TAG)
            .u64(self.steps)
            .u32(self.speed)
            .u64(self.seed);
    }

    /// 解码可选段，`tag` 已读取。
    pub(crate) fn decode_section(&mut self, r: &mut Reader) -> Result<(), String> {
        self.steps = r.u64()?;
        let speed = r.u32()?;
        if speed > MAX_RANDOM_TICK_SPEED {
            return Err("随机刻速率超出上限".into());
        }
        self.speed = speed;
        self.seed = r.u64()?;
        Ok(())
    }
}

/// 确定性 SplitMix64 哈希混淆。
pub(crate) fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// 计算区块坐标的稳定哈希值。
pub(crate) fn chunk_hash(c: Pos) -> u64 {
    let x = u64::from(hash_bits(c[0]));
    let y = u64::from(hash_bits(c[1]));
    let z = u64::from(hash_bits(c[2]));
    mix64(x ^ mix64(y.rotate_left(21) ^ mix64(z.rotate_left(42))))
}

/// 计算方块坐标的稳定哈希值。
pub(crate) fn pos_hash(p: Pos) -> u64 {
    chunk_hash(p)
}

/// 为指定 `(seed, step, chunk)` 按 `speed` 抽取确定性的世界坐标样本。
pub fn sample_chunk_cells(seed: u64, step: u64, chunk: Pos, speed: u32) -> Vec<BlockPos> {
    let count = speed.min(MAX_RANDOM_TICK_SPEED);
    if count == 0 {
        return Vec::new();
    }
    let base = chunk_hash(chunk) ^ mix64(seed ^ mix64(step));
    let ox = chunk[0].saturating_mul(coord(CHUNK_SIZE));
    let oy = chunk[1].saturating_mul(coord(CHUNK_SIZE));
    let oz = chunk[2].saturating_mul(coord(CHUNK_SIZE));
    let side = u64::from(CHUNK_SIZE as u32);
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..u64::from(count) {
        let h = mix64(base ^ i.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let lx = (h % side) as Coord;
        let ly = ((h >> 8) % side) as Coord;
        let lz = ((h >> 16) % side) as Coord;
        out.push(BlockPos::new(
            ox.saturating_add(lx),
            oy.saturating_add(ly),
            oz.saturating_add(lz),
        ));
    }
    out
}

/// 按步号确定性选出本步要采样的区块子集（保证有序且数量不超过 [`MAX_RANDOM_TICK_CHUNKS`]）。
pub fn pick_step_chunks(chunks: &[Pos], step: u64) -> Vec<Pos> {
    let mut sorted = chunks.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() <= MAX_RANDOM_TICK_CHUNKS {
        return sorted;
    }
    let len = sorted.len();
    let offset = (step as usize).wrapping_mul(MAX_RANDOM_TICK_CHUNKS) % len;
    (0..MAX_RANDOM_TICK_CHUNKS)
        .map(|i| sorted[(offset + i) % len])
        .collect()
}

/// 推进随机刻到 `until_ms`：返回实际推进的步数，并对每个选中格调用 `visit`。
pub(crate) fn run_random_ticks(
    state: &mut RandomTickState,
    cells: &mut Cells<'_>,
    until_ms: u64,
    active_chunks: Option<&BTreeSet<Pos>>,
    loaded_chunks: &[Pos],
    mut visit: impl FnMut(&mut Cells<'_>, BlockPos, u64, u64),
) -> u32 {
    let target = until_ms / RANDOM_TICK_STEP_MS;
    if target <= state.steps {
        return 0;
    }
    let due_steps = (target - state.steps).min(u64::from(MAX_RANDOM_TICK_STEPS));
    let pool: Vec<Pos> = match active_chunks {
        Some(active) => loaded_chunks
            .iter()
            .copied()
            .filter(|c| active.contains(c))
            .collect(),
        None => loaded_chunks.to_vec(),
    };
    let mut ran = 0u32;
    for _ in 0..due_steps {
        state.steps += 1;
        ran += 1;
        if state.speed == 0 || pool.is_empty() {
            continue;
        }
        let step = state.steps;
        let chosen = pick_step_chunks(&pool, step);
        for chunk in chosen {
            for pos in sample_chunk_cells(state.seed, step, chunk, state.speed) {
                if cells.block(pos).is_none() {
                    continue;
                }
                visit(cells, pos, state.seed, step);
            }
        }
    }
    ran
}
