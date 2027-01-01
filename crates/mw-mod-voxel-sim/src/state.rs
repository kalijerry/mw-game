//! 物理域状态：两类待查队列、已走的步数与游戏毫秒时钟。

use crate::cave_sim::{CaveSimOut, CaveSimState, DripFluid, DripleafTilt};
use crate::cells::{bp, Cells, PhysicsRead, Pos};
use crate::composter::ComposterMap;
use crate::fall::{key_of, FallMode, FallQueue};
use crate::fall_cluster::GravityVec;
use crate::flood::Flood;
use crate::fluid::FluidQueue;
use crate::leaves::LeafQueue;
use crate::random_tick::RandomTickState;
use crate::{FALL_STEP_MS, FLUID_STEP_MS};
use mw_world::{coord, BlockPos, Coord, CHUNK_SIZE};
mod notify_changed_many;

/// 单格重力方块因瞬态阻塞延后重试刚体移交的上限步数；超过后回退逐格兜底防悬空死循环。
pub const MAX_LOOSE_DEFERS: u8 = 64;

/// 物理域状态。内存里的修订 `rev` 不入编码，读档后从 0 开始。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhysicsState {
    pub(crate) now_ms: u64,
    pub(crate) fluid_steps: u64,
    pub(crate) fall_steps: u64,
    pub(crate) fluid: FluidQueue,
    pub(crate) fall: FallQueue,
    pub(crate) structural: Option<Box<crate::structural::Structural>>,
    pub(crate) flood: Flood,
    pub(crate) leaves: LeafQueue,
    pub(crate) cave: CaveSimState,
    pub(crate) random: RandomTickState,
    pub(crate) composters: ComposterMap,
    pub(crate) rev: u64,
    pub(crate) fire_disabled: bool,
    pub(crate) rod_pulses: mw_world::RodPulses,
}

impl PhysicsState {
    /// 从游戏毫秒 0 起的空状态，用于新世界。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从游戏毫秒 `now_ms` 起的空状态：此前的时间视为已走完，不产生欠时。
    /// 用于旧档首次打开，避免把整个游戏史当成欠时去补算。
    pub fn at(now_ms: u64) -> Self {
        Self {
            now_ms,
            fluid_steps: now_ms / FLUID_STEP_MS,
            fall_steps: now_ms / FALL_STEP_MS,
            random: RandomTickState::at(now_ms),
            ..Self::default()
        }
    }

    /// 宿主把冻结的那段时间整体跳过：时钟与步数抬到 `now_ms`，不产生欠时，队列原样保留。
    /// 用于维度停放期间物理不推进、恢复活动时从当下接着走；已不早于该时刻则什么都不做。
    pub fn skip_to(&mut self, now_ms: u64) {
        if now_ms <= self.now_ms {
            return;
        }
        self.now_ms = now_ms;
        self.fluid_steps = self.fluid_steps.max(now_ms / FLUID_STEP_MS);
        self.fall_steps = self.fall_steps.max(now_ms / FALL_STEP_MS);
        self.random.skip_to(now_ms);
    }

    /// 放弃欠下的步数，从当下接着走，队列原样保留。
    /// 用于载入存档：欠时只该抹平几帧卡顿，带进新的一局会让流体和下落长时间加速。
    pub fn drop_backlog(&mut self) {
        self.fluid_steps = self.fluid_steps.max(self.now_ms / FLUID_STEP_MS);
        self.fall_steps = self.fall_steps.max(self.now_ms / FALL_STEP_MS);
        self.random.skip_to(self.now_ms);
    }

    /// 已收到的最晚游戏毫秒。
    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// 已走过的流体步数。
    pub fn fluid_steps(&self) -> u64 {
        self.fluid_steps
    }

    /// 已走过的下落（含支撑）步数。
    pub fn fall_steps(&self) -> u64 {
        self.fall_steps
    }

    /// 流体欠时（毫秒），含不足一步的余量。
    pub fn owed_fluid_ms(&self) -> u64 {
        self.now_ms - self.fluid_steps * FLUID_STEP_MS
    }

    /// 下落与支撑欠时（毫秒），含不足一步的余量。
    pub fn owed_fall_ms(&self) -> u64 {
        self.now_ms - self.fall_steps * FALL_STEP_MS
    }

    /// 待更新的流体格数。
    pub fn pending_fluid(&self) -> usize {
        self.fluid.due.len()
    }

    /// 待灌水的格数。
    pub fn pending_flood(&self) -> usize {
        self.flood.len()
    }

    /// 爆炸炸掉了 `removed` 这些格子（已写进 `view`）：挨着大水体的缺口在停手后灌满到水面。
    ///
    /// 只认取之不尽且成片的水体，桶里倒出的小水池不算。水面高于 `ceiling`（海平面）
    /// 的高处湖泊只灌到 `ceiling`，免得顺着山坡一直漫下去。灌水从低处往高处，每步限量。
    pub fn flood_after_blast(&mut self, view: &dyn PhysicsRead, removed: &[Pos], ceiling: Coord) {
        self.structural_removed(removed.iter().copied());
        self.flood
            .seed(&Cells::new(view), removed, ceiling, self.fluid_steps);
    }

    /// 设置重力方块下落模式。此设置不写入存档，由宿主每次启动时设置。
    ///
    /// 从 [`FallMode::Bodies`] 切回 [`FallMode::Grid`] 时，会把已移交但尚未离场的格子
    /// 重新排回重力待查队列并清空兜底标记。
    pub fn set_fall_mode(&mut self, mode: FallMode) {
        if self.fall.mode == FallMode::Bodies && mode == FallMode::Grid {
            self.fall
                .gravity
                .extend(std::mem::take(&mut self.fall.handed));
            self.fall.grid_only.clear();
            self.fall.defer_counts.clear();
        }
        self.fall.mode = mode;
    }

    /// 当前重力方块下落模式（默认 [`FallMode::Grid`]）。
    pub fn fall_mode(&self) -> FallMode {
        self.fall.mode
    }

    /// 设置运行期环境重力向量（格/秒²，默认 [`crate::DEFAULT_GRAVITY`]，不写入存档）。
    ///
    /// 模长低于 [`crate::MIN_GRAVITY`] 或含非有限值时视作零重力，不触发下落且保留待查队列；
    /// 重力主导轴方向切换时会把未离场的已移交格与逐格兜底格重新排回待查队列按新方向复查。
    pub fn set_gravity(&mut self, gravity: [f64; 3]) {
        let old_dir = self.fall.fall_dir();
        let next = GravityVec::from_vec(gravity);
        let new_dir = next.fall_dir();
        self.fall.gravity_vec = next;
        if old_dir != new_dir {
            self.fall
                .gravity
                .extend(std::mem::take(&mut self.fall.handed));
            self.fall
                .gravity
                .extend(std::mem::take(&mut self.fall.grid_only));
            self.fall.defer_counts.clear();
        }
    }

    /// 当前运行期环境重力向量（格/秒²，默认 [`crate::DEFAULT_GRAVITY`]）。
    pub fn gravity(&self) -> [f64; 3] {
        self.fall.gravity_vec.as_vec()
    }

    /// 将这些位置的重力方块改为逐格下落兜底（宿主刚体交接失败时调用）。
    ///
    /// 会从已移交集合移除并重新排入重力待查队列，后续按 [`FallMode::Grid`] 规则逐格下落，
    /// 落地或碎裂前不会再重复上报到 [`crate::Proposed::loose`]。
    pub fn fall_in_grid(&mut self, positions: &[Pos]) {
        for &p in positions {
            let k = key_of(p);
            self.fall.handed.remove(&k);
            self.fall.defer_counts.remove(&k);
            self.fall.grid_only.insert(k);
            self.fall.gravity.insert(k);
        }
    }

    /// 将这些位置的重力方块从已移交集合放回待查队列，供下一物理步基于最新地形重试刚体移交。
    ///
    /// 用于宿主瞬态失败（如无核心刚体配额暂满、区块暂未载入或同帧爆炸改写部分格子），
    /// 不写入 `grid_only`；同一格连续延后超过 [`MAX_LOOSE_DEFERS`] 次时自动转入逐格兜底。
    pub fn defer_loose(&mut self, positions: &[Pos]) {
        for &p in positions {
            let k = key_of(p);
            self.fall.handed.remove(&k);
            if !self.fall.grid_only.contains(&k) {
                let count = self.fall.defer_counts.entry(k).or_insert(0);
                *count = count.saturating_add(1);
                if *count > MAX_LOOSE_DEFERS {
                    self.fall.defer_counts.remove(&k);
                    self.fall.grid_only.insert(k);
                }
            }
            self.fall.gravity.insert(k);
        }
    }

    /// 待查的重力方块格数。
    pub fn pending_gravity(&self) -> usize {
        self.fall.gravity.len()
    }

    /// 待查的支撑方块格数。
    pub fn pending_support(&self) -> usize {
        self.fall.support.len()
    }

    /// 待复查或待枯萎的树叶格数。
    pub fn pending_leaves(&self) -> usize {
        self.leaves.len()
    }

    /// 内存修订：每次 [`crate::commit`] 加一。
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// 宿主改了某格（玩家挖放、地形提交）：本格和邻格排入待查。
    pub fn notify_changed(&mut self, view: &dyn PhysicsRead, pos: Pos) {
        self.observe(&Cells::new(view), &[bp(pos)]);
    }

    /// 实体踩上垂滴叶时登记或刷新倾斜状态。
    pub fn step_on_dripleaf(&mut self, pos: Pos, now_ms: u64) -> DripleafTilt {
        self.cave.step_on_dripleaf(pos, now_ms)
    }

    /// 实体离开垂滴叶后开始自动复位计时。
    pub fn leave_dripleaf(&mut self, pos: Pos, now_ms: u64) {
        self.cave.leave_dripleaf(pos, now_ms);
    }

    /// 查询指定位置垂滴叶的当前倾斜状态。
    pub fn dripleaf_tilt(&self, pos: Pos) -> DripleafTilt {
        self.cave.dripleaf_tilt(pos)
    }

    /// 实体踩上脆冰时触发开裂（`immune == true` 如寒袭者免疫）。
    pub fn step_on_brittle_ice(&mut self, pos: Pos, now_ms: u64, immune: bool) -> bool {
        self.cave.step_on_brittle_ice(pos, now_ms, immune)
    }

    /// 查询指定位置脆冰的当前开裂阶段（0 表示完整）。
    pub fn brittle_ice_stage(&self, pos: Pos) -> u8 {
        self.cave.brittle_ice_stage(pos)
    }

    /// 登记待监测光照融落与暗处生长的冰锥顶端坐标。
    pub fn track_icicle(&mut self, top_pos: Pos, now_ms: u64) {
        self.cave.track_icicle(top_pos, now_ms);
    }

    /// 登记待催熟四阶段晶簇的晶簇母岩坐标。
    pub fn track_budding_crystal(&mut self, pos: Pos, now_ms: u64) {
        self.cave.track_budding_crystal(pos, now_ms);
    }

    /// 显式将失支撑或触发融落的尖刺顶端排入坠落队列。
    pub fn queue_spike_collapse(&mut self, top_pos: Pos) {
        self.cave.queue_spike_collapse(top_pos);
    }

    /// 查询滴水石锥上方是否存在水源或熔岩滴落源。
    pub fn drip_fluid_above(view: &dyn PhysicsRead, pos: Pos) -> Option<DripFluid> {
        CaveSimState::drip_fluid_above(view, pos)
    }

    /// 推进洞穴动态机制至 `now_ms`，返回拟议写入及坠落/碎冰/风铃事件。
    pub fn advance_cave(
        &mut self,
        view: &dyn PhysicsRead,
        now_ms: u64,
        light_at: impl Fn(Pos) -> u8,
        in_cinder_rift: impl Fn(Pos) -> bool,
    ) -> CaveSimOut {
        self.cave.advance(view, now_ms, light_at, in_cinder_rift)
    }

    /// 返回当前待推进的洞穴动态机制条目总数。
    pub fn cave_pending_count(&self) -> usize {
        self.cave.pending_count()
    }
}
