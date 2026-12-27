//! 内容校验与统计：引用了不存在的东西、完不成的条件、各章节有多少任务。
//! 断链和成环在 [`Book::build`] 里就查出来了。

use crate::{Book, Problem, Reward, Task};

/// 调用方告诉校验器游戏里有什么。
pub trait Known {
    /// 物品或方块存在。
    fn item(&self, key: &str) -> bool;
    /// 生存里拿得到：挖、种、掉落或做得出。
    fn obtainable(&self, key: &str) -> bool;
    /// 能手工合成（随身或工作台）；宿主只对这种合成上报 `craft`。
    fn handmade(&self, key: &str) -> bool;
    /// 生物种类存在。
    fn mob(&self, key: &str) -> bool;
    /// 维度存在。
    fn dimension(&self, key: &str) -> bool;
    /// 有玩法包上报这个计数。
    fn signal(&self, key: &str) -> bool;
}

/// 一个章节的任务数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterCount {
    /// 章节标识。
    pub id: String,
    /// 分组（默认内容里是时代或玩法包），取中文。
    pub group: String,
    /// 任务总数。
    pub quests: usize,
    /// 其中可选的。
    pub optional: usize,
}

fn task_problem(task: &Task, known: &dyn Known) -> Option<String> {
    let items = |keys: &[String], must_get: bool| {
        if let Some(k) = keys.iter().find(|k| !known.item(k)) {
            return Some(format!("物品 {k} 不存在"));
        }
        let stuck = must_get && !keys.iter().any(|k| known.obtainable(k));
        stuck.then(|| format!("{} 在生存里拿不到，任务完不成", keys.join("、")))
    };
    match task {
        Task::Have { item, .. } | Task::Submit { item, .. } | Task::Craft { item, .. } => {
            items(item.all(), true)
        }
        Task::Place { block, .. } => items(block.all(), true),
        Task::Break { block, .. } => items(block.all(), false),
        Task::Kill { mob, .. } => (mob.all().iter())
            .find(|k| !known.mob(k))
            .map(|k| format!("生物 {k} 不存在")),
        Task::Visit { dimension, .. } => {
            (!known.dimension(dimension)).then(|| format!("维度 {dimension} 不存在"))
        }
        Task::Signal { key, .. } => (!known.signal(key)).then(|| format!("没有人上报计数 {key}")),
        Task::Check {} => None,
    }
}

impl Book {
    /// 对照游戏内容查每个任务的条件、奖励和图标。
    pub fn audit(&self, known: &dyn Known) -> Vec<Problem> {
        let mut problems = Vec::new();
        for q in self.quests() {
            let mut report = |what: String| {
                problems.push(Problem {
                    id: q.id.clone(),
                    what,
                })
            };
            for what in q.tasks.iter().filter_map(|t| task_problem(t, known)) {
                report(what);
            }
            let rewards = q.rewards.iter().flat_map(|r| match r {
                Reward::Item { item, .. } => vec![item],
                Reward::Choice { options } => options.iter().map(|s| &s.item).collect(),
                _ => Vec::new(),
            });
            let icon = (!q.icon.is_empty()).then_some(&q.icon);
            for k in rewards.chain(icon).filter(|k| !known.item(k)) {
                report(format!("奖励或图标里的 {k} 不存在"));
            }
            if q.need.is_some_and(|n| n as usize > q.requires.len()) {
                report("need 比前置数量还多".into());
            }
        }
        problems
    }

    /// 要手工合成、但东西只能用机器做的任务：宿主不会上报，玩家永远完不成。
    pub fn craft_misses(&self, known: &dyn Known) -> Vec<Problem> {
        let mut misses = Vec::new();
        for q in self.quests() {
            for task in &q.tasks {
                let Task::Craft { item, .. } = task else {
                    continue;
                };
                if !item.all().iter().any(|k| known.handmade(k)) {
                    let keys = item.all().join("、");
                    misses.push(Problem {
                        id: q.id.clone(),
                        what: format!("{keys} 只能用机器做，craft 记不到，改用 place 或 have"),
                    });
                }
            }
        }
        misses
    }

    /// 按章节顺序数任务。
    pub fn counts(&self) -> Vec<ChapterCount> {
        let mut counts: Vec<ChapterCount> = (self.chapters().iter())
            .map(|c| ChapterCount {
                id: c.id.clone(),
                group: c.group.get("zh").to_owned(),
                quests: 0,
                optional: 0,
            })
            .collect();
        let at: std::collections::BTreeMap<String, usize> = (counts.iter().enumerate())
            .map(|(i, c)| (c.id.clone(), i))
            .collect();
        for q in self.quests() {
            if let Some(&i) = at.get(&q.chapter) {
                counts[i].quests += 1;
                counts[i].optional += usize::from(q.optional);
            }
        }
        counts
    }
}
