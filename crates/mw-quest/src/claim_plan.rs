//! 批量领奖规划器：按章节或全书收集可领奖励，容量不足时保留待领，绝不吞奖。

use crate::{Book, Outcome, Progress, Reward};

/// 批量领奖的范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimScope<'a> {
    /// 全书所有章节。
    All,
    /// 指定章节标识。
    Chapter(&'a str),
}

/// 一次批量领奖的执行结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClaimBatch {
    /// 本次成功领取的任务标识。
    pub claimed: Vec<String>,
    /// 因背包容量不足而暂缓、仍保持可领状态的任务标识。
    pub deferred: Vec<String>,
    /// 含有多选一奖励、需玩家手动选择而跳过的任务标识。
    pub skipped_choice: Vec<String>,
    /// 本次成功领取汇总出的物品、经验与工分。
    pub outcome: Outcome,
}

impl ClaimBatch {
    /// 是否有因容量不足而留待后续领取的任务。
    pub fn has_deferred(&self) -> bool {
        !self.deferred.is_empty()
    }
}

impl Progress {
    /// 按范围批量领取奖励。
    ///
    /// `can_fit` 接收单个任务的物品奖励清单，返回当前背包是否能放下；返回 `true` 时，
    /// 调用方应把这些物品计入已占用容量，以便后续任务继续判断。返回 `false` 的任务不会
    /// 被标记为已领，始终保留在 `deferred` 中供玩家清理背包后继续领取。
    /// 不含物品奖励（仅经验/工分）的任务不受容量限制。
    pub fn claim_batch(
        &mut self,
        book: &Book,
        player: u64,
        scope: ClaimScope<'_>,
        mut can_fit: impl FnMut(&[(String, u32)]) -> bool,
    ) -> ClaimBatch {
        let mut batch = ClaimBatch::default();
        for quest in book.quests() {
            if let ClaimScope::Chapter(chapter) = scope {
                if quest.chapter != chapter {
                    continue;
                }
            }
            if !self.claimable(quest, player) {
                continue;
            }
            let has_choice = quest
                .rewards
                .iter()
                .any(|r| matches!(r, Reward::Choice { .. }));
            if has_choice {
                batch.skipped_choice.push(quest.id.clone());
                continue;
            }
            let items: Vec<(String, u32)> = quest
                .rewards
                .iter()
                .filter_map(|r| match r {
                    Reward::Item { item, count } => Some((item.clone(), *count)),
                    _ => None,
                })
                .collect();
            if !items.is_empty() && !can_fit(&items) {
                batch.deferred.push(quest.id.clone());
                continue;
            }
            if let Ok(given) = self.claim(quest, player, &[]) {
                batch.outcome.grant(given);
                batch.claimed.push(quest.id.clone());
            }
        }
        batch
    }
}
