//! 全服账本：每个团队一份进度，以及玩家操作的执行结果。宿主存读整个账本。

use crate::{Book, ClaimError, Command, Progress, Reward};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 各团队的进度。键由宿主定：没有队伍的玩家用自己的键。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    teams: BTreeMap<u64, Progress>,
}

/// 一次操作要宿主对背包和玩家做的事。宿主办不成时丢掉本次账本改动。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// 从操作者背包收走。
    pub take: Vec<(String, u32)>,
    /// 发给操作者。
    pub give: Vec<(String, u32)>,
    /// 经验。
    pub xp: u64,
    /// 工分。
    pub coins: u64,
}

impl Outcome {
    pub(crate) fn grant(&mut self, rewards: Vec<Reward>) {
        for reward in rewards {
            match reward {
                Reward::Item { item, count } => self.give.push((item, count)),
                Reward::Xp { amount } => self.xp += u64::from(amount),
                Reward::Coins { amount } => self.coins += u64::from(amount),
                // 领取时已换成选中的物品。
                Reward::Choice { .. } => {}
            }
        }
    }
}

impl Ledger {
    /// 某个团队的进度；还没有记录时是空的。
    pub fn team(&self, team: u64) -> Progress {
        self.teams.get(&team).cloned().unwrap_or_default()
    }

    /// 改某个团队的进度。
    pub fn team_mut(&mut self, team: u64) -> &mut Progress {
        self.teams.entry(team).or_default()
    }

    /// 玩家入队后把自己单独做过的并进团队；重复调用结果不变。返回是否有变化。
    pub fn join(&mut self, solo: u64, team: u64) -> bool {
        if solo == team {
            return false;
        }
        let Some(own) = self.teams.get(&solo).cloned() else {
            return false;
        };
        let before = self.team(team);
        self.team_mut(team).merge(&own);
        *self.team_mut(team) != before
    }
}

impl Progress {
    /// 把另一份进度并进来，各项取多的一边。
    pub fn merge(&mut self, other: &Progress) {
        for (id, theirs) in &other.entries {
            let mine = self.entries.entry(id.clone()).or_default();
            for (key, &n) in &theirs.counts {
                let have = mine.counts.entry(key.clone()).or_default();
                *have = (*have).max(n);
            }
            mine.rounds = mine.rounds.max(theirs.rounds);
            mine.done_at = mine.done_at.max(theirs.done_at);
            for (&player, &round) in &theirs.claimed {
                let have = mine.claimed.entry(player).or_default();
                *have = (*have).max(round);
            }
            mine.told.extend(&theirs.told);
        }
    }

    /// 任务做完后每名玩家只提示一次：该提示时记下并返回完成时的游戏毫秒。
    pub fn announce(&mut self, id: &str, player: u64) -> Option<u64> {
        let entry = self.entries.get_mut(id)?;
        let done_at = entry.done_at?;
        entry.told.insert(player).then_some(done_at)
    }

    /// 和 `old` 不一样的任务记录，宿主写日志只记这一份。
    pub fn changed_from(&self, old: &Progress) -> Progress {
        let entries = self.entries.iter();
        Progress {
            entries: (entries.filter(|(id, e)| old.entries.get(*id) != Some(e)))
                .map(|(id, e)| (id.clone(), e.clone()))
                .collect(),
        }
    }

    /// 把 [`Progress::changed_from`] 记下的记录写回去。
    pub fn apply(&mut self, changes: &Progress) {
        for (id, entry) in &changes.entries {
            self.entries.insert(id.clone(), entry.clone());
        }
    }

    /// 执行一个玩家操作；`held` 查操作者背包里某物品的数量。
    pub fn execute(
        &mut self,
        book: &Book,
        player: u64,
        command: &Command,
        held: impl Fn(&str) -> u32,
        now_ms: u64,
    ) -> Result<Outcome, ClaimError> {
        let mut out = Outcome::default();
        let find = |id: &str| book.quest(id).ok_or(ClaimError::NotDone);
        match command {
            Command::Claim { quest, picks } => {
                out.grant(self.claim(find(quest)?, player, picks)?);
            }
            Command::ClaimAll => {
                for quest in book.quests() {
                    let choice = (quest.rewards.iter()).any(|r| matches!(r, Reward::Choice { .. }));
                    if !choice && self.claimable(quest, player) {
                        out.grant(self.claim(quest, player, &[])?);
                    }
                }
            }
            Command::Submit { quest } => {
                out.take = self.submit(find(quest)?, held, now_ms).0;
            }
            Command::Check { quest } => {
                self.check(find(quest)?, now_ms);
            }
            // 改书不动进度，由宿主处理。
            Command::Edit { .. } => {}
        }
        Ok(out)
    }
}
