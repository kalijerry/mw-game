//! 火焰、雷暴避雷针信号与水冰互转的物理域接线（纯底座、零外部依赖）。
//!
//! `doFireTick` 开关与避雷针短暂脉冲均为运行期规则状态，不改变 `base:voxel_sim` v1 存档格式。

use crate::cells::{PhysicsRead, Pos};
use crate::PhysicsState;
use mw_world::{
    fire_step, fire_steps, frost_step, frost_steps, thunder_steps, thunder_strike, BlockAccess,
    BlockId, BlockPos, ChunkPos, Coord, FireStepCtx, FrostEnv, LightningStrike, Precipitation,
    ThunderCtx, LIGHTNING_STEP_MS,
};

struct ReadWorld<'a>(&'a dyn PhysicsRead);

impl BlockAccess for ReadWorld<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.block([pos.x, pos.y, pos.z])
    }
}

/// 一次规则推进的种子与时间窗。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimWindow {
    /// 世界种子。
    pub seed: u64,
    /// 起始游戏毫秒。
    pub from_ms: u64,
    /// 结束游戏毫秒。
    pub to_ms: u64,
}

impl PhysicsState {
    /// 设置 `doFireTick` 火焰推进门控（默认开启）。
    pub fn set_do_fire_tick(&mut self, enabled: bool) {
        self.fire_disabled = !enabled;
    }

    /// 查询当前是否允许火焰蔓延、燃尽与熔岩引燃。
    pub fn do_fire_tick(&self) -> bool {
        !self.fire_disabled
    }

    /// 记录一次避雷针引雷，激活 15 强度短暂脉冲。
    pub fn record_rod_pulse(&mut self, pos: Pos, now_ms: u64) {
        self.rod_pulses
            .trigger(BlockPos::new(pos[0], pos[1], pos[2]), now_ms);
    }

    /// 查询指定坐标避雷针在 `now_ms` 时的信号强度（激活期为 15，否则为 0）。
    pub fn rod_signal_at(&self, pos: Pos, now_ms: u64) -> u8 {
        self.rod_pulses
            .signal_at(BlockPos::new(pos[0], pos[1], pos[2]), now_ms)
    }

    /// 清理已过期的避雷针脉冲记录。
    pub fn prune_rod_pulses(&mut self, now_ms: u64) {
        self.rod_pulses.prune(now_ms);
    }

    /// 在时间窗 `win` 内推进确定性火焰规则（受 `doFireTick` 门控）。
    pub fn step_fire(
        &self,
        view: &dyn PhysicsRead,
        win: SimWindow,
        chunks: &[ChunkPos],
        raining: bool,
        rain_at: impl Fn(Coord, Coord) -> Precipitation,
    ) -> Vec<(Pos, BlockId)> {
        if self.fire_disabled {
            return Vec::new();
        }
        let world = ReadWorld(view);
        let reg = view.registry();
        let ctx = FireStepCtx {
            do_fire_tick: true,
            raining,
        };
        let mut out = Vec::new();
        for step in fire_steps(win.from_ms, win.to_ms) {
            for (p, b) in fire_step(
                &world,
                reg,
                win.seed,
                step,
                chunks.iter().copied(),
                ctx,
                &rain_at,
            ) {
                out.push(([p.x, p.y, p.z], b));
            }
        }
        out
    }

    /// 在时间窗 `win` 内推进确定性结冰与热光源融冰规则。
    pub fn step_frost(
        &self,
        view: &dyn PhysicsRead,
        win: SimWindow,
        chunks: &[ChunkPos],
        env_at: impl Fn(BlockPos) -> FrostEnv,
    ) -> Vec<(Pos, BlockId)> {
        let world = ReadWorld(view);
        let reg = view.registry();
        let mut out = Vec::new();
        for step in frost_steps(win.from_ms, win.to_ms) {
            for (p, b) in frost_step(&world, reg, win.seed, step, chunks.iter().copied(), &env_at) {
                out.push(([p.x, p.y, p.z], b));
            }
        }
        out
    }

    /// 在时间窗 `win` 内判定确定性雷暴落雷，命中避雷针时自动登记 15 强度脉冲。
    pub fn step_thunder(
        &mut self,
        view: &dyn PhysicsRead,
        win: SimWindow,
        chunks: &[ChunkPos],
        thunder: bool,
        chance_den: u64,
    ) -> Vec<LightningStrike> {
        self.rod_pulses.prune(win.to_ms);
        if !thunder || chunks.is_empty() {
            return Vec::new();
        }
        let world = ReadWorld(view);
        let reg = view.registry();
        let ctx = ThunderCtx {
            thunder,
            do_fire_tick: !self.fire_disabled,
            chance_den,
        };
        let mut strikes = Vec::new();
        for step in thunder_steps(win.from_ms, win.to_ms) {
            if let Some(strike) = thunder_strike(&world, reg, win.seed, step, chunks, ctx) {
                if let Some(rod) = strike.rod {
                    self.rod_pulses
                        .trigger(rod, step.saturating_mul(LIGHTNING_STEP_MS));
                }
                strikes.push(strike);
            }
        }
        strikes
    }
}
