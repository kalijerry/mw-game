//! 区域谐场核容量、回复与节点配方准入判定。

use crate::{millis, RiteError, RiteState, Vec10, CAST, FLOW, TOUGH};
use serde::{Deserialize, Serialize};
/// 每个谐场核提供的额外容量上限。
pub const CORE_CAP: u32 = 500;
/// 每个谐场核提供的额外每秒回复量。
pub const CORE_REGEN: u32 = 3;
/// 单个区域允许放置的谐场核数量上限。
pub const CORE_MAX: u32 = 2;

/// 区域的谐场核配置与基础容量/回复参数。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneCores {
    /// 区域基础谐场容量。
    pub base_cap: u32,
    /// 区域基础每秒回复量。
    pub base_regen: u32,
    /// 当前已放置的谐场核数量（至多 [`CORE_MAX`]）。
    pub cores: u32,
}
impl RiteState for ZoneCores {
    fn valid(&self) -> bool {
        self.cores <= CORE_MAX
    }
}
impl ZoneCores {
    /// 放置一个谐场核；已达 [`CORE_MAX`] 上限时返回 [`RiteError::Full`]。
    pub fn place(&mut self) -> Result<(), RiteError> {
        if self.cores >= CORE_MAX {
            return Err(RiteError::Full("本区谐场核已达上限".into()));
        }
        self.cores += 1;
        Ok(())
    }
    /// 移除一个谐场核（最少降至 0），并将当前值 `cur` 截断至新容量上限后返回。
    pub fn remove(&mut self, cur: u32) -> u32 {
        self.cores = self.cores.saturating_sub(1);
        cur.min(self.cap())
    }
    /// 当前总容量上限。
    pub fn cap(&self) -> u32 {
        self.base_cap
            .saturating_add(self.cores.saturating_mul(CORE_CAP))
    }
    /// 当前总每秒回复量。
    pub fn regen(&self) -> u32 {
        self.base_regen
            .saturating_add(self.cores.saturating_mul(CORE_REGEN))
    }
    /// 在持续消耗速率 `drain_per_s` 下从 `cur` 耗尽所需毫秒数；不大于回复速率时返回 `None`。
    pub fn time_to_empty_ms(&self, cur: u32, drain_per_s: u32) -> Option<u64> {
        (drain_per_s > self.regen())
            .then(|| millis(cur.min(self.cap()), drain_per_s - self.regen()))
    }
}
/// 校验节点配方前置条件：稳定度至少 70、存在稳频元件，且灌注谐质满足流 200、韧 80、铸 80。
pub fn node_recipe_ok(
    stability: u32,
    infuse: &Vec10,
    has_stabilizer: bool,
) -> Result<(), RiteError> {
    if stability < 70 {
        return Err(RiteError::TierTooLow("稳定度需要达到 70".into()));
    }
    if !has_stabilizer {
        return Err(RiteError::Refused("缺稳频元件".into()));
    }
    for (i, n) in [(FLOW, 200), (TOUGH, 80), (CAST, 80)] {
        if infuse[i] < n {
            return Err(RiteError::Insufficient(n - infuse[i]));
        }
    }
    Ok(())
}
