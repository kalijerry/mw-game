//! 生质祭坛档位、符文槽位、生质账户与反应釜换算。

use crate::{millis, RiteData, RiteError, RiteState, Runes};
use serde::{Deserialize, Serialize};
/// 生质祭坛核心档位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AltarTier {
    /// 一级核心。
    T1,
    /// 二级核心。
    T2,
    /// 三级核心。
    T3,
}
/// 返回指定祭坛核心档位对应的符文槽位总数。
pub fn rune_slots(t: AltarTier) -> u32 {
    match t {
        AltarTier::T1 => 0,
        AltarTier::T2 => 8,
        AltarTier::T3 => 12,
    }
}

/// 生质祭坛状态，记录档位、符文规则及容量/速度符文数量。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Altar {
    rules: Runes,
    tier: AltarTier,
    cap: u32,
    speed: u32,
}
impl RiteState for Altar {
    fn valid(&self) -> bool {
        self.rules.valid() && self.cap.saturating_add(self.speed) <= rune_slots(self.tier)
    }
}
impl Altar {
    /// 使用内置默认符文规则构造祭坛；符文总数超过槽位上限时返回 [`RiteError::Full`]。
    pub fn new(tier: AltarTier, cap_runes: u32, speed_runes: u32) -> Result<Self, RiteError> {
        Self::with_runes(tier, cap_runes, speed_runes, RiteData::builtin().runes)
    }
    /// 使用指定符文规则构造祭坛；校验失败时返回 [`RiteError::Full`]。
    pub fn with_runes(
        tier: AltarTier,
        cap_runes: u32,
        speed_runes: u32,
        rules: Runes,
    ) -> Result<Self, RiteError> {
        let a = Self {
            rules,
            tier,
            cap: cap_runes,
            speed: speed_runes,
        };
        if !a.valid() {
            return Err(RiteError::Full("符文槽已满".into()));
        }
        Ok(a)
    }
    /// 祭坛当前储量上限（毫升）。
    pub fn cap_ml(&self) -> u32 {
        10_000 + self.cap * self.rules.capacity_ml
    }
    /// 祭坛当前灌注速度（毫升每秒）。
    pub fn speed_per_s(&self) -> u32 {
        20 + self.speed * self.rules.speed_per_s
    }
    /// The stored portion runs first. Only then does the supply-limited phase begin.
    pub fn run_ms(&self, cost_ml: u32, stored: u32, inflow_per_s: u32) -> u64 {
        let fast = stored.min(self.cap_ml()).min(cost_ml);
        let rate = self.speed_per_s();
        if inflow_per_s >= rate {
            return millis(cost_ml, rate);
        }
        millis(fast, rate).saturating_add(millis(cost_ml - fast, inflow_per_s))
    }
}
/// 返回 1 至 3 级储质宝珠对应的生质账户上限（毫升）；其余等级返回 0。
pub fn account_cap(orb: u8) -> u32 {
    match orb {
        1 => 5_000,
        2 => 25_000,
        3 => 125_000,
        _ => 0,
    }
}
/// 将反应釜投入的原料份数换算为生质毫升数（每份 20 毫升）。
pub fn reactor_ml(units: u32) -> u32 {
    20u32.saturating_mul(units)
}

/// 绑定储质宝珠的生质账户状态与区域装置维持计数。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    orb: u8,
    milli_ml: u64,
    started: bool,
}
impl RiteState for Account {
    fn valid(&self) -> bool {
        account_cap(self.orb) > 0 && self.milli_ml <= u64::from(account_cap(self.orb)) * 1000
    }
}
impl Account {
    /// 创建指定宝珠等级与初始储量（毫升）的账户；等级无效或超上限时返回 [`RiteError::NoCapacity`]。
    pub fn new(orb: u8, stored_ml: u32) -> Result<Self, RiteError> {
        let a = Self {
            orb,
            milli_ml: u64::from(stored_ml) * 1000,
            started: false,
        };
        if !a.valid() {
            return Err(RiteError::NoCapacity);
        }
        Ok(a)
    }
    /// 当前可用生质余额（毫升，内部毫毫升向下取整）。
    pub fn balance_ml(&self) -> u32 {
        (self.milli_ml / 1000) as u32
    }
    /// 向账户存入 `ml` 毫升；超出宝珠上限时不改变余额并返回 [`RiteError::NoCapacity`]。
    pub fn deposit(&mut self, ml: u32) -> Result<(), RiteError> {
        let total = self.milli_ml + u64::from(ml) * 1000;
        if total > u64::from(account_cap(self.orb)) * 1000 {
            return Err(RiteError::NoCapacity);
        }
        self.milli_ml = total;
        Ok(())
    }
    /// 启动区域装置，一次性扣除 5,000 毫升并开始维持计费；已启动或余额不足时拒绝。
    pub fn start_zone(&mut self) -> Result<(), RiteError> {
        if self.started {
            return Err(RiteError::Refused("区域装置已经启动".into()));
        }
        self.milli_ml = self
            .milli_ml
            .checked_sub(5_000_000)
            .ok_or_else(|| RiteError::Refused("生质账户不足".into()))?;
        self.started = true;
        Ok(())
    }
    /// True if still operating at the end of this interval. Refill to resume.
    pub fn tick_upkeep(&mut self, dt_ms: u64) -> bool {
        if !self.started {
            return false;
        }
        self.milli_ml = self.milli_ml.saturating_sub(dt_ms.saturating_mul(10));
        self.milli_ml > 0
    }
}
