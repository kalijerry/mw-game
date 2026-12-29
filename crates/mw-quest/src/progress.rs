//! 一个团队的进度。宿主把游戏事件喂进来，这里判定哪些任务完成了。

use crate::{Book, Quest, Task};
use mw_coord::Coord;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 驱动进度的游戏事件。
#[derive(Clone, Copy, Debug)]
pub enum Event<'a> {
    /// 合成出了物品。
    Crafted(&'a str, u32),
    /// 放置了一个方块。
    Placed(&'a str),
    /// 挖掉了一个方块。
    Broke(&'a str),
    /// 击败了一只生物。
    Killed(&'a str),
    /// 玩家现在在哪个维度的哪个水平位置。
    At(&'a str, [Coord; 2]),
    /// 玩法包上报的计数增量。
    Signal(&'a str, u32),
}

impl Event<'_> {
    fn add(&self, task: &Task) -> u32 {
        match (task, *self) {
            (Task::Craft { item, .. }, Event::Crafted(k, n)) if item.accepts(k) => n,
            (Task::Place { block, .. }, Event::Placed(k)) if block.accepts(k) => 1,
            (Task::Break { block, .. }, Event::Broke(k)) if block.accepts(k) => 1,
            (Task::Kill { mob, .. }, Event::Killed(k)) if mob.accepts(k) => 1,
            (Task::Signal { key, .. }, Event::Signal(k, n)) if key == k => n,
            (
                Task::Visit {
                    dimension,
                    at,
                    radius,
                },
                Event::At(d, pos),
            ) if dimension == d => {
                let near = |a: Coord, b: Coord| a.abs_diff(b) <= (*radius).into();
                u32::from(at.is_none_or(|[x, z]| near(x, pos[0]) && near(z, pos[1])))
            }
            _ => 0,
        }
    }
}

/// 任务对这个团队处于什么状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestState {
    /// 前置没满足。
    Locked,
    /// 正在进行。
    Open,
    /// 本轮已完成。
    Done,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Entry {
    /// 按 [`Task::key`] 记的数量。
    pub counts: BTreeMap<String, u32>,
    /// 完成过几轮。
    pub rounds: u32,
    /// 本轮完成时的游戏毫秒；未完成为空。
    pub done_at: Option<u64>,
    /// 各玩家领到第几轮。
    pub claimed: BTreeMap<u64, u32>,
    /// 已经收到过这个任务完成提示的玩家。
    pub told: BTreeSet<u64>,
}

/// 一个团队的进度账本，整个存进世界。书里删掉的任务进度保留，加回来接着算。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub(crate) entries: BTreeMap<String, Entry>,
}

impl Progress {
    /// 某个任务现在的状态。
    pub fn state(&self, quest: &Quest) -> QuestState {
        if self
            .entries
            .get(&quest.id)
            .is_some_and(|e| e.done_at.is_some())
        {
            return QuestState::Done;
        }
        let met = quest.requires.iter().filter(|r| self.rounds(r) > 0).count();
        let all = quest.requires.len();
        let want = quest.need.map_or(all, |n| (n as usize).min(all));
        if met >= want || self.rounds(&quest.id) > 0 {
            QuestState::Open
        } else {
            QuestState::Locked
        }
    }

    /// 完成过几轮。
    pub fn rounds(&self, id: &str) -> u32 {
        self.entries.get(id).map_or(0, |e| e.rounds)
    }

    /// 某个任务本轮完成时的游戏毫秒；未完成或没有记录时为 `None`。
    pub fn done_at(&self, id: &str) -> Option<u64> {
        self.entries.get(id).and_then(|e| e.done_at)
    }

    /// 某条条件现在的数量。
    pub fn count(&self, quest: &Quest, task: &Task) -> u32 {
        let have = self
            .entries
            .get(&quest.id)
            .and_then(|e| e.counts.get(&task.key()));
        have.copied().unwrap_or(0).min(task.target())
    }

    fn open<'a>(&self, book: &'a Book, ids: &[String]) -> Vec<&'a Quest> {
        ids.iter()
            .filter_map(|id| book.quest(id))
            .filter(|q| self.state(q) == QuestState::Open)
            .collect()
    }

    pub(crate) fn settle(&mut self, quest: &Quest, now_ms: u64) -> bool {
        let done = quest
            .tasks
            .iter()
            .all(|t| self.count(quest, t) >= t.target());
        if done {
            let e = self.entries.entry(quest.id.clone()).or_default();
            e.rounds = e.rounds.saturating_add(1);
            e.done_at = Some(now_ms);
        }
        done
    }

    pub(crate) fn put(&mut self, quest: &Quest, task: &Task, value: u32) {
        let e = self.entries.entry(quest.id.clone()).or_default();
        e.counts.insert(task.key(), value.min(task.target()));
    }

    /// 记一个事件，返回这次新完成的任务标识。只有进行中的任务累计。
    pub fn record(&mut self, book: &Book, event: Event<'_>, now_ms: u64) -> Vec<String> {
        let mut completed = Vec::new();
        // 先取进行中的名单：同一个事件不会接着算给刚解锁的后续任务。
        let watching = book.index.watching(&event);
        for quest in self.open(book, watching) {
            let mut touched = false;
            for task in &quest.tasks {
                let add = event.add(task);
                if add > 0 {
                    let next = self.count(quest, task).saturating_add(add);
                    self.put(quest, task, next);
                    touched = true;
                }
            }
            if touched && self.settle(quest, now_ms) {
                completed.push(quest.id.clone());
            }
        }
        completed
    }

    /// 按成员背包刷新“持有”条件；`held` 查一名成员手里某物品的数量。
    pub fn observe_held(
        &mut self,
        book: &Book,
        held: impl Fn(&str) -> u32,
        now_ms: u64,
    ) -> Vec<String> {
        let mut completed = Vec::new();
        for quest in self.open(book, book.index.holding()) {
            let mut touched = false;
            for task in &quest.tasks {
                if let Task::Have { item, .. } = task {
                    let total = item
                        .all()
                        .iter()
                        .fold(0u32, |n, k| n.saturating_add(held(k)));
                    // 只进不退：用掉之后仍然算数。
                    if total.min(task.target()) > self.count(quest, task) {
                        self.put(quest, task, total);
                        touched = true;
                    }
                }
            }
            if touched && self.settle(quest, now_ms) {
                completed.push(quest.id.clone());
            }
        }
        completed
    }

    /// 交付一个进行中任务缺的物品。返回要从背包收走的清单和任务是否因此完成。
    pub fn submit(
        &mut self,
        quest: &Quest,
        held: impl Fn(&str) -> u32,
        now_ms: u64,
    ) -> (Vec<(String, u32)>, bool) {
        let mut taken: BTreeMap<String, u32> = BTreeMap::new();
        if self.state(quest) != QuestState::Open {
            return (Vec::new(), false);
        }
        for task in &quest.tasks {
            let Task::Submit { item, .. } = task else {
                continue;
            };
            let mut count = self.count(quest, task);
            for key in item.all() {
                let used = taken.get(key).copied().unwrap_or(0);
                let n = held(key).saturating_sub(used).min(task.target() - count);
                if n > 0 {
                    *taken.entry(key.clone()).or_default() += n;
                    count += n;
                }
            }
            self.put(quest, task, count);
        }
        let done = !taken.is_empty() && self.settle(quest, now_ms);
        (taken.into_iter().collect(), done)
    }

    /// 玩家勾选一个进行中任务的确认项；返回任务是否因此完成。
    pub fn check(&mut self, quest: &Quest, now_ms: u64) -> bool {
        let check = Task::Check {};
        if self.state(quest) != QuestState::Open || !quest.tasks.contains(&check) {
            return false;
        }
        self.put(quest, &check, 1);
        self.settle(quest, now_ms)
    }

    /// 可重复任务冷却到点后开始新一轮。
    pub fn refresh(&mut self, book: &Book, now_ms: u64) {
        for quest in book.quests() {
            let (Some(wait), Some(e)) = (quest.repeat_ms, self.entries.get_mut(&quest.id)) else {
                continue;
            };
            if e.done_at
                .is_some_and(|at| now_ms >= at.saturating_add(wait))
            {
                e.done_at = None;
                e.counts.clear();
            }
        }
    }
}
