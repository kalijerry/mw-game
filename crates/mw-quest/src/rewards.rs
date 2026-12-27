//! 领奖。进度全队共享，奖励每名玩家各领一份。

use crate::{Progress, Quest, Reward};

/// 领不了的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimError {
    /// 任务还没完成。
    NotDone,
    /// 这一轮已经领过。
    Claimed,
    /// 没有为每个多选一奖励选好，或选的序号不存在。
    BadChoice,
}

impl Progress {
    /// 这名玩家有没有可领的奖励。
    pub fn claimable(&self, quest: &Quest, player: u64) -> bool {
        !quest.rewards.is_empty()
            && self
                .entries
                .get(&quest.id)
                .is_some_and(|e| e.claimed.get(&player).copied().unwrap_or(0) < e.rounds)
    }

    /// 领取一份。`picks` 按顺序给每个多选一奖励指定序号。
    /// 返回应发的东西，多选一已换成选中的物品；发不进背包时由宿主负责不提交本次账本。
    pub fn claim(
        &mut self,
        quest: &Quest,
        player: u64,
        picks: &[usize],
    ) -> Result<Vec<Reward>, ClaimError> {
        if self.rounds(&quest.id) == 0 {
            return Err(ClaimError::NotDone);
        }
        if !self.claimable(quest, player) {
            return Err(ClaimError::Claimed);
        }
        let mut picks = picks.iter();
        let mut given = Vec::with_capacity(quest.rewards.len());
        for reward in &quest.rewards {
            given.push(match reward {
                Reward::Choice { options } => {
                    let stack = picks
                        .next()
                        .and_then(|&i| options.get(i))
                        .ok_or(ClaimError::BadChoice)?;
                    Reward::Item {
                        item: stack.item.clone(),
                        count: stack.count,
                    }
                }
                other => other.clone(),
            });
        }
        if let Some(e) = self.entries.get_mut(&quest.id) {
            e.claimed.insert(player, e.rounds);
        }
        Ok(given)
    }
}
