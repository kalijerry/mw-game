//! 打靶产生：只有极小一部分变成反物质。

/// 低于这个能量打不出反物质。
pub const THRESHOLD_MEV: u32 = 200;
/// 造一份要花的电。
pub const ENERGY_PER_UNIT: u64 = 2_000_000;
/// 攒一份要的束流强度乘毫秒（专用靶）。
const WORK_PER_UNIT: u64 = 600_000_000;
/// 每攒这么多份，靶件就活化报废一个。
const UNITS_PER_TARGET: u64 = 8;

/// 打靶的地方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// 专用打靶机：产率高，耗电惊人。
    Dedicated,
    /// 和束流装置共用：便宜，但只能用排给它的那部分时间。
    Shared,
}

impl Target {
    /// 产率的分母：共用靶要四倍的束流时间。
    fn slowness(self) -> u64 {
        match self {
            Target::Dedicated => 1,
            Target::Shared => 4,
        }
    }

    /// 运转时每秒耗电。
    pub fn power(self) -> u64 {
        match self {
            Target::Dedicated => 4_000,
            Target::Shared => 800,
        }
    }
}

/// 一段时间打靶的产出。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// 捕到的份数。
    pub units: u64,
    /// 活化、要进衰减池的靶件数。
    pub spent_targets: u64,
}

/// 一台打靶机攒下的进度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Maker {
    target: Target,
    work: u64,
    since_target: u64,
}

impl Maker {
    /// 一台还没开过的打靶机。
    pub fn new(target: Target) -> Self {
        Self {
            target,
            work: 0,
            since_target: 0,
        }
    }

    /// 攒下的进度，存档用：（功，距离下一个废靶的份数）。
    pub fn progress(&self) -> (u64, u64) {
        (self.work, self.since_target)
    }

    /// 按存档恢复进度。
    pub fn restore(target: Target, (work, since_target): (u64, u64)) -> Self {
        let per_unit = WORK_PER_UNIT * target.slowness();
        Self {
            target,
            work: work % per_unit,
            since_target: since_target % UNITS_PER_TARGET,
        }
    }

    /// 用给定能量和强度的束打 `millis` 毫秒。能量不够时什么都没有。
    pub fn run(&mut self, energy_mev: u32, intensity: u32, millis: u64) -> Output {
        if energy_mev < THRESHOLD_MEV {
            return Output::default();
        }
        let per_unit = WORK_PER_UNIT * self.target.slowness();
        let total = u128::from(self.work) + u128::from(intensity) * u128::from(millis);
        let units = u64::try_from(total / u128::from(per_unit)).unwrap_or(u64::MAX);
        // 余数小于 per_unit，放得下。
        self.work = (total % u128::from(per_unit)) as u64;
        let counted = self.since_target.saturating_add(units);
        self.since_target = counted % UNITS_PER_TARGET;
        Output {
            units,
            spent_targets: counted / UNITS_PER_TARGET,
        }
    }
}
