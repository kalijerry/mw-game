//! 把各层叠成一本书。自定义内容写错时记下问题并绕开，不让世界打不开。

use crate::{Chapter, Layer, Quest, Reward, Task};
use std::collections::{BTreeMap, BTreeSet};

/// 合并时发现并绕开的问题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// 出问题的章节或任务标识。
    pub id: String,
    /// 说明与处理办法。
    pub what: String,
}

/// 合并好的任务书。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    chapters: Vec<Chapter>,
    quests: BTreeMap<String, Quest>,
}

fn valid_id(id: &str) -> bool {
    id.split_once(':')
        .is_some_and(|(ns, name)| !ns.is_empty() && !name.is_empty())
        && !id.contains(char::is_whitespace)
}

fn broken(quest: &Quest) -> Option<&'static str> {
    if quest.tasks.is_empty() {
        return Some("没有完成条件");
    }
    for task in &quest.tasks {
        if task.target() == 0 {
            return Some("完成条件的数量是 0");
        }
        let empty = match task {
            Task::Have { item, .. } | Task::Submit { item, .. } | Task::Craft { item, .. } => {
                item.all().is_empty()
            }
            Task::Place { block, .. } | Task::Break { block, .. } => block.all().is_empty(),
            Task::Kill { mob, .. } => mob.all().is_empty(),
            _ => false,
        };
        if empty {
            return Some("完成条件没写对象");
        }
    }
    let bad_reward = quest.rewards.iter().any(|r| match r {
        Reward::Item { count, .. } => *count == 0,
        Reward::Choice { options } => options.is_empty() || options.iter().any(|s| s.count == 0),
        _ => false,
    });
    bad_reward.then_some("奖励是空的")
}

impl Book {
    /// 按顺序叠加：底座默认、各玩法包默认、世界自定义。
    pub fn build<'a>(layers: impl IntoIterator<Item = &'a Layer>) -> (Self, Vec<Problem>) {
        let mut chapters: BTreeMap<String, Chapter> = BTreeMap::new();
        let mut quests: BTreeMap<String, Quest> = BTreeMap::new();
        let mut problems = Vec::new();
        let mut report = |id: &str, what: String| {
            problems.push(Problem {
                id: id.to_owned(),
                what,
            })
        };
        for layer in layers {
            if layer.drop_defaults {
                chapters.clear();
                quests.clear();
            }
            for id in &layer.remove {
                chapters.remove(id);
                quests.retain(|key, q| key != id && &q.chapter != id);
            }
            let mut seen = BTreeSet::new();
            for c in &layer.chapters {
                if !valid_id(&c.id) {
                    report(&c.id, "章节标识要写成 包名:名称，已忽略".into());
                    continue;
                }
                if !seen.insert(&c.id) {
                    report(&c.id, "同一层写了两次，以后写的为准".into());
                }
                chapters.insert(c.id.clone(), c.clone());
            }
            for q in &layer.quests {
                if !valid_id(&q.id) {
                    report(&q.id, "任务标识要写成 包名:名称，已忽略".into());
                    continue;
                }
                if !seen.insert(&q.id) {
                    report(&q.id, "同一层写了两次，以后写的为准".into());
                }
                match broken(q) {
                    Some(why) => report(&q.id, format!("{why}，已忽略")),
                    None => {
                        quests.insert(q.id.clone(), q.clone());
                    }
                }
            }
        }
        quests.retain(|id, q| {
            let known = chapters.contains_key(&q.chapter);
            if !known {
                report(id, format!("章节 {} 不存在，已忽略", q.chapter));
            }
            known
        });
        let ids: BTreeSet<String> = quests.keys().cloned().collect();
        for (id, q) in &mut quests {
            q.requires.retain(|r| {
                let ok = ids.contains(r) && r != id;
                if !ok {
                    report(id, format!("前置 {r} 不存在，已去掉"));
                }
                ok
            });
        }
        for id in stuck(&quests) {
            report(&id, "前置成环、永远解不开，已清掉它的前置".into());
            if let Some(q) = quests.get_mut(&id) {
                q.requires.clear();
            }
        }
        let mut chapters: Vec<_> = chapters.into_values().collect();
        chapters.sort_by(|a, b| (a.order, &a.id).cmp(&(b.order, &b.id)));
        (Book { chapters, quests }, problems)
    }

    /// 章节，按章节栏里的顺序。
    pub fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }

    /// 全部任务，按标识排序。
    pub fn quests(&self) -> impl Iterator<Item = &Quest> {
        self.quests.values()
    }

    /// 按标识找任务。
    pub fn quest(&self, id: &str) -> Option<&Quest> {
        self.quests.get(id)
    }
}

/// 把能解开的任务一批批解开，剩下解不开的每次挑一个在环上的。
fn stuck(quests: &BTreeMap<String, Quest>) -> Vec<String> {
    let mut open: BTreeSet<&str> = BTreeSet::new();
    let mut cut = Vec::new();
    loop {
        let before = open.len();
        for (id, q) in quests {
            let met = q
                .requires
                .iter()
                .filter(|r| open.contains(r.as_str()))
                .count();
            let want = q
                .need
                .map_or(q.requires.len(), |n| (n as usize).min(q.requires.len()));
            if met >= want {
                open.insert(id);
            }
        }
        if open.len() == quests.len() {
            return cut;
        }
        if open.len() > before {
            continue;
        }
        // 沿着没解开的前置往回走，第一个重复到的任务一定在环上。
        let Some(mut at) = quests.keys().find(|id| !open.contains(id.as_str())) else {
            return cut;
        };
        let mut walked = BTreeSet::new();
        while walked.insert(at) {
            let next = quests[at]
                .requires
                .iter()
                .find(|r| !open.contains(r.as_str()));
            let Some(next) = next else { break };
            at = next;
        }
        open.insert(at);
        cut.push(at.clone());
    }
}
