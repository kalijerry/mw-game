//! 开门/断电/漏气缓冲与失稳倒计时状态机。
//!
//! 只依赖游戏刻数（整数运算），短波动期间只扣减洁净度而不立刻判死整批，
//! 且保证 `step(a + b)` 与先 `step(a)` 再 `step(b)` 得到完全一致的状态。

use crate::self_check::RepairAction;

/// 洁净度千分比上限（100_000 表示 100.000%）。
pub const MAX_CLEANLINESS_MILLI: u32 = 100_000;

/// 缓冲与衰减参数（均按游戏刻计，默认按 20 刻/秒标定）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StabilityConfig {
    /// 短波动缓冲刻数；超过后判定失稳。
    pub grace_ticks: u64,
    /// 开门时每刻洁净度衰减（千分比 %，1000 = 1%）。
    pub door_open_decay_per_tick_milli: u32,
    /// 断电时每刻洁净度衰减（千分比 %）。
    pub power_out_decay_per_tick_milli: u32,
    /// 漏气时每刻洁净度衰减（千分比 %）。
    pub leak_decay_per_tick_milli: u32,
    /// 无扰动时每刻洁净度恢复（千分比 %）。
    pub recover_per_tick_milli: u32,
    /// 维持当前批次所需的最低洁净度（千分比 %）。
    pub min_cleanliness_milli: u32,
    /// 洁净度上限（千分比 %）。
    pub max_cleanliness_milli: u32,
}

impl Default for StabilityConfig {
    fn default() -> Self {
        Self {
            grace_ticks: 100,
            door_open_decay_per_tick_milli: 250,
            power_out_decay_per_tick_milli: 400,
            leak_decay_per_tick_milli: 600,
            recover_per_tick_milli: 300,
            min_cleanliness_milli: 80_000,
            max_cleanliness_milli: MAX_CLEANLINESS_MILLI,
        }
    }
}

/// 当前存在的扰动标志。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Disturbance {
    /// 有密封门处于开启状态。
    pub door_open: bool,
    /// 供电中断或功率不足。
    pub power_lost: bool,
    /// 围合外壳存在漏气缺口。
    pub leaking: bool,
}

impl Disturbance {
    /// 是否存在任意扰动。
    pub const fn is_active(self) -> bool {
        self.door_open || self.power_lost || self.leaking
    }

    /// 优先级最高的建议修复动作。
    pub const fn top_hint(self) -> RepairAction {
        if self.leaking {
            RepairAction::SealLeak
        } else if self.power_lost {
            RepairAction::RestorePower
        } else if self.door_open {
            RepairAction::CloseDoor
        } else {
            RepairAction::None
        }
    }
}

/// 洁净室运行稳定性阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StabilityPhase {
    /// 无扰动且洁净度达标。
    Stable,
    /// 正在缓冲或恢复中：只扣洁净度/等待恢复，不判死整批。
    Buffering,
    /// 超过缓冲时长或洁净度跌破最低阈值，当前批次失稳。
    Destabilized,
}

/// 供界面展示的失稳倒计时与状态快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StabilitySnapshot {
    /// 当前阶段。
    pub phase: StabilityPhase,
    /// 当前洁净度百分比（0..=100，向下取整）。
    pub cleanliness_pct: u8,
    /// 当前洁净度千分比（0..=100_000）。
    pub cleanliness_milli: u32,
    /// 连续扰动已持续的游戏刻数。
    pub disturbance_ticks: u64,
    /// 预计失稳倒计时（刻）；无扰动时为 `None`，已失稳时为 `Some(0)`。
    pub countdown_ticks: Option<u64>,
    /// 建议修复动作。
    pub hint: RepairAction,
}

/// 洁净室稳定性状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StabilityState {
    /// 当前洁净度千分比（0..=max_cleanliness_milli）。
    pub cleanliness_milli: u32,
    /// 当前连续扰动累计刻数。
    pub disturbance_ticks: u64,
    /// 当前阶段。
    pub phase: StabilityPhase,
}

impl StabilityState {
    /// 用初始洁净度百分比（0..=100）建立稳定状态。
    pub fn new(initial_cleanliness_pct: u8) -> Self {
        let clamped = u32::from(initial_cleanliness_pct.min(100));
        Self {
            cleanliness_milli: clamped * 1000,
            disturbance_ticks: 0,
            phase: StabilityPhase::Stable,
        }
    }

    /// 当前洁净度整数百分比（0..=100）。
    pub fn cleanliness_pct(&self) -> u8 {
        (self.cleanliness_milli / 1000).min(100) as u8
    }

    /// 推进 `ticks` 个游戏刻并返回最新快照。
    ///
    /// 采用饱和线性运算，保证分步推进与一次性推进结果严格一致。
    pub fn step(
        &mut self,
        ticks: u64,
        disturbance: Disturbance,
        config: &StabilityConfig,
    ) -> StabilitySnapshot {
        if disturbance.is_active() {
            let decay_rate = total_decay_rate(disturbance, config);
            let drop = decay_rate.saturating_mul(ticks);
            let kept = u64::from(self.cleanliness_milli).saturating_sub(drop);
            self.cleanliness_milli = kept.min(u64::from(config.max_cleanliness_milli)) as u32;
            self.disturbance_ticks = self.disturbance_ticks.saturating_add(ticks);
            self.phase = if self.disturbance_ticks > config.grace_ticks
                || self.cleanliness_milli < config.min_cleanliness_milli
            {
                StabilityPhase::Destabilized
            } else {
                StabilityPhase::Buffering
            };
        } else {
            self.disturbance_ticks = 0;
            let gain = u64::from(config.recover_per_tick_milli).saturating_mul(ticks);
            let next = u64::from(self.cleanliness_milli)
                .saturating_add(gain)
                .min(u64::from(config.max_cleanliness_milli));
            self.cleanliness_milli = next as u32;
            self.phase = if self.cleanliness_milli >= config.min_cleanliness_milli {
                StabilityPhase::Stable
            } else {
                StabilityPhase::Buffering
            };
        }
        self.snapshot(disturbance, config)
    }

    /// 只读生成当前快照与预计失稳倒计时。
    pub fn snapshot(
        &self,
        disturbance: Disturbance,
        config: &StabilityConfig,
    ) -> StabilitySnapshot {
        let countdown_ticks = if self.phase == StabilityPhase::Destabilized {
            Some(0)
        } else if !disturbance.is_active() {
            None
        } else {
            let grace_left = config.grace_ticks.saturating_sub(self.disturbance_ticks);
            let rate = total_decay_rate(disturbance, config);
            let margin_left = if rate == 0 {
                u64::MAX
            } else {
                let headroom = u64::from(
                    self.cleanliness_milli
                        .saturating_sub(config.min_cleanliness_milli),
                );
                // 跌破 min_cleanliness_milli 需要严格大于 headroom，向上取整 +1 或整除边界处理。
                headroom / rate + 1
            };
            Some(grace_left.min(margin_left))
        };

        StabilitySnapshot {
            phase: self.phase,
            cleanliness_pct: self.cleanliness_pct(),
            cleanliness_milli: self.cleanliness_milli,
            disturbance_ticks: self.disturbance_ticks,
            countdown_ticks,
            hint: disturbance.top_hint(),
        }
    }
}

fn total_decay_rate(disturbance: Disturbance, config: &StabilityConfig) -> u64 {
    let mut rate = 0u64;
    if disturbance.door_open {
        rate = rate.saturating_add(u64::from(config.door_open_decay_per_tick_milli));
    }
    if disturbance.power_lost {
        rate = rate.saturating_add(u64::from(config.power_out_decay_per_tick_milli));
    }
    if disturbance.leaking {
        rate = rate.saturating_add(u64::from(config.leak_decay_per_tick_milli));
    }
    rate
}
