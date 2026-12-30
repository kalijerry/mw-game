//! 一键批量领奖后的数值汇总，供界面直接提示已领、暂缓与待选数量。

use crate::ClaimBatch;
use serde::{Deserialize, Serialize};

/// 一键批量领奖后的数值汇总。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimSummary {
    /// 成功领取的任务数。
    pub claimed_count: usize,
    /// 因容量不足保留待领的任务数。
    pub deferred_count: usize,
    /// 因包含多选一奖励而跳过的任务数。
    pub skipped_choice_count: usize,
    /// 本次领取获得的经验总量。
    pub xp: u64,
    /// 本次领取获得的工分总量。
    pub coins: u64,
    /// 本次领取发放的物品组数。
    pub item_stacks: usize,
    /// 本次领取发放的物品总件数。
    pub item_total: u64,
}

impl ClaimSummary {
    /// 是否仍有未领取的任务（容量不足暂缓或待手动选择）。
    pub fn has_remaining(&self) -> bool {
        self.deferred_count > 0 || self.skipped_choice_count > 0
    }

    /// 本次是否干净完成：无暂缓且无跳过。
    pub fn is_clean(&self) -> bool {
        !self.has_remaining()
    }
}

impl ClaimBatch {
    /// 生成便于界面展示与日志记录的批量领奖汇总。
    pub fn summary(&self) -> ClaimSummary {
        let item_total = self.outcome.give.iter().fold(0u64, |acc, (_, count)| {
            acc.saturating_add(u64::from(*count))
        });
        ClaimSummary {
            claimed_count: self.claimed.len(),
            deferred_count: self.deferred.len(),
            skipped_choice_count: self.skipped_choice.len(),
            xp: self.outcome.xp,
            coins: self.outcome.coins,
            item_stacks: self.outcome.give.len(),
            item_total,
        }
    }
}
