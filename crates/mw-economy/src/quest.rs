//! 观察式任务定义、团队进度账本、奖励领取与章节数据校验。
use crate::{coin_reward, DataError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 任务的完成目标条件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// 获得指定物品。
    Obtain(String),
    /// 放置指定对象。
    Place(String),
    /// 交付指定物品达到目标数量。
    Deliver {
        /// 需交付的物品标识。
        item: String,
        /// 需交付的目标数量。
        qty: u32,
    },
    /// 抵达指定地点或阶段。
    Reach(String),
    /// 成形指定物品。
    Form(String),
}

/// 驱动任务进度推进的观察事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// 获得了指定物品。
    Obtained(String),
    /// 放置了指定对象。
    Placed(String),
    /// 交付了若干指定物品。
    Delivered {
        /// 交付的物品标识。
        item: String,
        /// 本次交付的数量。
        qty: u32,
    },
    /// 抵达了指定地点或阶段。
    Reached(String),
    /// 成形了指定物品。
    Formed(String),
    /// 订单被取消（不推进任何任务进度）。
    OrderCancelled,
}

/// 完成任务后发放的奖励。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reward {
    /// 奖励指定数量的工分。
    Coins(u32),
    /// 奖励若干 `(物品标识, 数量)`。
    Items(Vec<(String, u32)>),
    /// 奖励指定等级（1 至 4）的奖励袋。
    Bag(u8),
}

/// 一条引导任务的定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quest {
    /// 任务唯一标识。
    pub id: String,
    /// 所属章节标识。
    pub chapter: String,
    /// 任务完成目标。
    pub goal: Goal,
    /// 是否为带星标的关键任务。
    pub star: bool,
    /// 完成后可领取的奖励。
    pub reward: Reward,
    /// 是否为可选任务。
    pub optional: bool,
}

/// 领取任务奖励失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimError {
    /// 任务不存在或团队尚未完成。
    NotDone,
    /// 该任务奖励已被领取。
    AlreadyClaimed,
}

impl Goal {
    fn observation(&self, ev: &Event) -> Option<(u32, u32)> {
        match (self, ev) {
            (Self::Obtain(a), Event::Obtained(b))
            | (Self::Place(a), Event::Placed(b))
            | (Self::Reach(a), Event::Reached(b))
            | (Self::Form(a), Event::Formed(b))
                if a == b =>
            {
                Some((1, 1))
            }
            (Self::Deliver { item, qty }, Event::Delivered { item: k, qty: n })
                if item == k && *qty > 0 && *n > 0 =>
            {
                Some((*n, *qty))
            }
            _ => None,
        }
    }
}

/// 团队任务进度、完成者与奖励领取账本，事件按编号去重。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    done: BTreeMap<String, u64>,
    progress: BTreeMap<String, u32>,
    claimed: BTreeSet<String>,
    seen_events: BTreeSet<u64>,
}

impl Book {
    /// 按事件编号幂等应用一条观察事件，返回本次新完成的任务标识列表。
    pub fn apply(
        &mut self,
        quests: &[Quest],
        event_id: u64,
        player: u64,
        ev: &Event,
    ) -> Vec<String> {
        let mut completed = Vec::new();
        if !self.seen_events.insert(event_id) {
            return completed;
        }
        for q in quests {
            if self.done.contains_key(&q.id) {
                continue;
            }
            let Some((add, target)) = q.goal.observation(ev) else {
                continue;
            };
            let current = self.progress.entry(q.id.clone()).or_default();
            *current = current.saturating_add(add).min(target);
            if *current == target {
                self.done.insert(q.id.clone(), player);
                completed.push(q.id.clone());
            }
        }
        completed
    }
    /// 依次应用多条 `(事件编号, 玩家标识, 事件)` 并汇总新完成的任务标识列表。
    pub fn apply_all(&mut self, quests: &[Quest], events: &[(u64, u64, Event)]) -> Vec<String> {
        events
            .iter()
            .flat_map(|(id, player, ev)| self.apply(quests, *id, *player, ev))
            .collect()
    }
    /// 查询指定任务的当前累计进度；未记录时返回 0。
    pub fn progress(&self, id: &str) -> u32 {
        self.progress.get(id).copied().unwrap_or_default()
    }
    /// 查询团队中完成该任务的玩家标识；未完成返回 `None`。
    pub fn team_done(&self, id: &str) -> Option<u64> {
        self.done.get(id).copied()
    }
    /// 领取已完成任务的奖励；工分奖励按星标数额发放。
    pub fn claim(&mut self, quests: &[Quest], id: &str) -> Result<Reward, ClaimError> {
        let q = quests
            .iter()
            .find(|q| q.id == id)
            .ok_or(ClaimError::NotDone)?;
        if self.team_done(id).is_none() {
            return Err(ClaimError::NotDone);
        }
        if !self.claimed.insert(id.to_owned()) {
            return Err(ClaimError::AlreadyClaimed);
        }
        Ok(match &q.reward {
            Reward::Coins(_) => Reward::Coins(coin_reward(q.star)),
            other => other.clone(),
        })
    }
    pub(crate) fn valid(&self) -> bool {
        self.claimed.iter().all(|id| self.done.contains_key(id))
            && self.done.keys().all(|id| self.progress(id) > 0)
    }
}

/// required_firsts 由配方可达性检查提供，包含禁止奖励的首件及直接原料。
pub fn check_rewards(quests: &[Quest], required_firsts: &BTreeSet<String>) -> Vec<DataError> {
    let mut errors = Vec::new();
    let mut ids = BTreeSet::new();
    for q in quests {
        let mut fail = |s: &str| errors.push(DataError(format!("任务 {}，{s}", q.id)));
        if q.id.trim().is_empty() || !ids.insert(&q.id) {
            fail("重复或空标识");
        }
        match &q.reward {
            Reward::Items(items) => {
                if items.is_empty() {
                    fail("缺少奖励");
                }
                for (key, count) in items {
                    if required_firsts.contains(key) {
                        fail(&format!("主线必需物品 {key}"));
                    }
                    if key.trim().is_empty() || *count == 0 {
                        fail("无效奖励物品");
                    }
                }
            }
            Reward::Bag(tier) if !(1..=4).contains(tier) => fail("无效奖励袋等级"),
            Reward::Coins(n) if *n != coin_reward(q.star) => fail("任务工分与星标不符"),
            _ => {}
        }
    }
    errors
}

/// 校验每个主线章节的任务数量是否处于 10 至 25 个之间。
pub fn check_chapters(quests: &[Quest], main: &[&str]) -> Vec<DataError> {
    let mut errors = Vec::new();
    for &chapter in main {
        let count = quests.iter().filter(|q| q.chapter == chapter).count();
        if !(10..=25).contains(&count) {
            errors.push(DataError(format!(
                "主线章节 {chapter} 有 {count} 个任务，应为 10 至 25 个"
            )));
        }
    }
    errors
}
