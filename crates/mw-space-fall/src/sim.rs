//! 附着空间重力方块物理状态管理器与 120 Hz 确定性推进入口。
use crate::collide::{step_body, BodyStep};
use crate::settle::{build_exited, try_settle};
use crate::trigger::{process_triggers, SpaceQueue, TriggerState};
use crate::types::{ExitedBody, FallingBody, SpaceEnv, StepOutcome, MAX_STEPS_PER_ADVANCE};
use mw_motion::{Pose, Quat};
use mw_physics::{StepClock, FIXED_DT};
use mw_space::Placed;
use mw_space_store::{Space, SpaceKey};
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 全部附着空间的重力方块待查队列与活动下落体状态。
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceFall {
    pub(crate) next_id: u64,
    pub(crate) clocks: BTreeMap<SpaceKey, StepClock>,
    pub(crate) queues: BTreeMap<SpaceKey, SpaceQueue>,
    pub(crate) bodies: BTreeMap<u64, FallingBody>,
}

impl Default for SpaceFall {
    fn default() -> Self {
        Self::new()
    }
}

impl SpaceFall {
    /// 创建空的附着空间重力方块状态管理器。
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_id: 1,
            clocks: BTreeMap::new(),
            queues: BTreeMap::new(),
            bodies: BTreeMap::new(),
        }
    }

    /// 当前所有活动下落体，按编号升序。
    pub fn bodies(&self) -> impl Iterator<Item = &FallingBody> {
        self.bodies.values()
    }

    /// 指定附着空间内的全部活动下落体，按编号升序。
    pub fn bodies_in(&self, host: SpaceKey) -> impl Iterator<Item = &FallingBody> {
        self.bodies.values().filter(move |b| b.host == host)
    }

    /// 按编号查询单个下落体。
    #[must_use]
    pub fn body(&self, id: u64) -> Option<&FallingBody> {
        self.bodies.get(&id)
    }

    /// 活动下落体总数。
    #[must_use]
    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    /// 指定空间内当前待查格数量。
    #[must_use]
    pub fn pending_count(&self, host: SpaceKey) -> usize {
        self.queues.get(&host).map_or(0, |q| q.pending.len())
    }

    /// 指定空间内当前休眠（静止或失重）重力方块数量。
    #[must_use]
    pub fn dormant_count(&self, host: SpaceKey) -> usize {
        self.queues.get(&host).map_or(0, |q| q.dormant.len())
    }

    /// 通知指定空间内某格发生变化（该格及 6 邻格排入待查队列）。
    pub fn notify_changed(&mut self, host: SpaceKey, space: Option<&Space>, pos: BlockPos) {
        self.queues.entry(host).or_default().notice(space, pos);
    }

    /// 批量通知指定空间内多格发生变化。
    pub fn notify_changed_many(
        &mut self,
        host: SpaceKey,
        space: Option<&Space>,
        positions: &[BlockPos],
    ) {
        if positions.is_empty() {
            return;
        }
        let queue = self.queues.entry(host).or_default();
        for &pos in positions {
            queue.notice(space, pos);
        }
    }

    /// 显式唤醒指定空间内的全部休眠重力方块（例如旋转启转、推力突变或读档后）。
    pub fn wake_space(&mut self, host: SpaceKey) {
        if let Some(q) = self.queues.get_mut(&host) {
            q.wake_all();
        }
    }

    /// 在冻结、解冻、传送或读档边界重置该空间的 120 Hz 步时钟，避免补帧或制造虚假冲量。
    pub fn reset_space_clock(&mut self, host: SpaceKey, now_ms: u64) {
        self.clocks.insert(host, StepClock::new(now_ms));
    }

    /// 宿主空间被移除（拆环、载具停车或撞毁）时，撤出该空间全部活动下落体并换算至外层世界。
    pub fn remove_space(&mut self, host: SpaceKey, placed: Option<&Placed>) -> Vec<ExitedBody> {
        self.queues.remove(&host);
        self.clocks.remove(&host);
        let ids: Vec<u64> = self
            .bodies
            .values()
            .filter(|b| b.host == host)
            .map(|b| b.id)
            .collect();
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let Some(body) = self.bodies.remove(&id) else {
                continue;
            };
            let exited = match placed {
                Some(p) => build_exited(&body, p),
                None => ExitedBody {
                    host: body.host,
                    body_id: body.id,
                    pose: Pose {
                        at: body.pos,
                        turn: Quat::IDENTITY,
                        velocity: body.vel,
                        spin: [0.0; 3],
                    },
                    cells: body.cells,
                },
            };
            out.push(exited);
        }
        out
    }

    /// 按固定 120 Hz 步长（`dt = 1/120` 秒）推进指定附着空间一步。
    pub fn step_space_once(
        &mut self,
        host: SpaceKey,
        space: &mut Space,
        reg: &dyn BlockRegistry,
        env: &SpaceEnv<'_>,
    ) -> StepOutcome {
        let mut outcome = StepOutcome::default();
        let active_in_host = self.bodies.values().filter(|b| b.host == host).count();
        let queue = self.queues.entry(host).or_default();
        let mut spawned = Vec::new();
        let mut trigger_state = TriggerState {
            queue,
            active_count: active_in_host,
            next_id: &mut self.next_id,
            out_bodies: &mut spawned,
            outcome: &mut outcome,
        };
        process_triggers(host, space, reg, env, &mut trigger_state);
        for body in spawned {
            self.bodies.insert(body.id, body);
        }

        let ids: Vec<u64> = self
            .bodies
            .values()
            .filter(|b| b.host == host)
            .map(|b| b.id)
            .collect();

        let grid = &env.placed.grid;
        let queue = self.queues.entry(host).or_default();
        for id in ids {
            let Some(body) = self.bodies.get_mut(&id) else {
                continue;
            };
            match step_body(body, space, reg, env, FIXED_DT) {
                BodyStep::Active => {}
                BodyStep::ReadyToSettle => {
                    if try_settle(body, space, grid, reg, queue, &mut outcome) {
                        self.bodies.remove(&id);
                    }
                }
                BodyStep::Exited => {
                    if let Some(removed) = self.bodies.remove(&id) {
                        outcome.exited.push(build_exited(&removed, &env.placed));
                    }
                }
            }
        }
        outcome
    }

    /// 使用有理 120 Hz 时钟将指定空间推进到不晚于 `until_ms` 的游戏时刻。
    ///
    /// 单次调用最多执行 [`MAX_STEPS_PER_ADVANCE`] 步；不同帧率/步进切分到达同一时刻时，
    /// 只要传入一致的实时参考系采样闭包 `env_at(step_ms)`，结果位级一致。
    pub fn advance_space_to<'a, F>(
        &mut self,
        host: SpaceKey,
        space: &mut Space,
        reg: &dyn BlockRegistry,
        until_ms: u64,
        mut env_at: F,
    ) -> StepOutcome
    where
        F: FnMut(u64) -> SpaceEnv<'a>,
    {
        let clock = self
            .clocks
            .entry(host)
            .or_insert_with(|| StepClock::new(until_ms));
        let steps = if until_ms <= clock.origin_ms() {
            0
        } else {
            let elapsed = u128::from(until_ms - clock.origin_ms());
            let target_step = ((elapsed * 3) / 25) as u64;
            target_step
                .saturating_sub(clock.step_index())
                .min(MAX_STEPS_PER_ADVANCE)
        };
        let mut step_clock = *clock;
        let mut outcome = StepOutcome::default();
        for _ in 0..steps {
            step_clock.advance_one();
            let step_ms = step_clock.time_ms();
            let env = env_at(step_ms);
            outcome.extend(self.step_space_once(host, space, reg, &env));
        }
        self.clocks.insert(host, step_clock);
        outcome
    }
}
