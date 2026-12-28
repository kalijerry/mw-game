//! 舰长：定阶段，按固定节拍合出一次决策。

use crate::gunner;
use crate::helm;
use crate::orders::{Orders, Telegraph};
use crate::profile::Profile;
use crate::sight::Sight;
use mw_gunnery::TurretId;
use std::collections::BTreeMap;

/// 两次决策之间的游戏时间。
pub const DECIDE_MS: u64 = 500;

/// 浸水到这里就弃船。
const ABANDON: f64 = 0.85;
/// 撤退后浸水降到撤退线以下这么多才回头再战。
const RALLY: f64 = 0.15;

/// 现在在做什么。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// 没看到对手。
    #[default]
    Patrol,
    /// 追近。
    Approach,
    /// 占位对射。
    Engage,
    /// 受损后撤，能打的炮继续打。
    Withdraw,
    /// 要沉了，停车停火。
    Abandon,
}

/// 舰长记着的事。
#[derive(Clone, Debug, PartialEq)]
pub struct Memory {
    /// 下一次决策的游戏时间。
    pub due_ms: u64,
    /// 阶段。
    pub phase: Phase,
    /// 用哪一舷对敌：1 右舷，-1 左舷。
    pub side: f64,
    /// 本次交战开头的仰角和方向偏差（毫度）；丢失目标后重掷。
    pub bias: [f64; 2],
    /// 按落点攒出的修正量（毫度）：仰角、方向。
    pub correction: [f64; 2],
    /// 看到过几次对手。
    pub engagements: u64,
    /// 解算被对手机动甩开过几次。
    pub jinks: u64,
    /// 修正量是照对手的什么速度攒的。
    pub target_velocity: Option<[f64; 3]>,
    /// 各炮打过几发。
    pub shots: BTreeMap<TurretId, u32>,
    /// 齐射从何时开始等。
    pub salvo_since: Option<u64>,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            due_ms: 0,
            phase: Phase::Patrol,
            side: 1.0,
            bias: [0.0; 2],
            correction: [0.0; 2],
            engagements: 0,
            jinks: 0,
            target_velocity: None,
            shots: BTreeMap::new(),
            salvo_since: None,
        }
    }
}

/// 一艘敌舰的舰长。
#[derive(Clone, Debug, PartialEq)]
pub struct Captain {
    /// 决定误差和节奏的种子。
    pub seed: u64,
    /// 难度和打法。
    pub profile: Profile,
    /// 全部状态。
    pub memory: Memory,
}

impl Captain {
    /// 一位还没见过对手的舰长。
    #[must_use]
    pub fn new(seed: u64, profile: Profile) -> Self {
        Self {
            seed,
            profile,
            memory: Memory::default(),
        }
    }

    /// 下一次该在什么游戏时间决策。
    #[must_use]
    pub fn due_ms(&self) -> u64 {
        self.memory.due_ms
    }

    /// 做一次决策；还没到时间返回 `None`。
    pub fn decide(&mut self, sight: &Sight) -> Option<Orders> {
        if sight.now_ms < self.memory.due_ms {
            return None;
        }
        self.memory.due_ms = (sight.now_ms / DECIDE_MS + 1) * DECIDE_MS;
        let memory = &mut self.memory;
        let flooding = sight.own.condition.flooding;
        let mobility = sight.own.condition.mobility;
        if flooding >= ABANDON {
            memory.phase = Phase::Abandon;
            memory.salvo_since = None;
            return Some(Orders::default());
        }
        let Some(target) = sight.target else {
            memory.phase = Phase::Patrol;
            memory.target_velocity = None;
            memory.salvo_since = None;
            return Some(Orders {
                telegraph: Telegraph::Slow.limited(mobility),
                ..Orders::default()
            });
        };
        let skill = self.profile.skill.spec();
        if memory.phase == Phase::Patrol {
            memory.engagements += 1;
            let roll = |axis| gunner::noise(self.seed, u64::MAX, memory.engagements, axis);
            memory.bias = [roll(0) * skill.range_error, roll(1) * skill.across_error];
            memory.correction = [0.0; 2];
            memory.phase = Phase::Approach;
        }
        let limit = self.profile.style.withdraw_at();
        let disarmed = sight
            .own
            .guns
            .iter()
            .all(|g| g.ap == 0 && g.he == 0 && g.turret.chambered().is_none());
        if flooding >= limit || disarmed {
            memory.phase = Phase::Withdraw;
        } else if memory.phase == Phase::Withdraw && flooding < limit - RALLY {
            memory.phase = Phase::Engage;
        }
        let (telegraph, rudder) = helm::steer(
            memory,
            sight.now_ms,
            &sight.own,
            &target,
            self.profile,
            self.seed,
        );
        gunner::correct(memory, sight, &target, &skill, self.seed);
        let guns = gunner::man(memory, sight, &target, &skill, self.seed);
        Some(Orders {
            telegraph: telegraph.limited(mobility),
            rudder,
            guns,
        })
    }
}
