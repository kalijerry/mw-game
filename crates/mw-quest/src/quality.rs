//! 默认任务的质量校验：重复、逐档凑数、键名当标题、奖励单一、只要求持有。
//! 只查机器能判断的；前置有没有因果、说明是否属实仍要人看。标准见 `docs/guides/quest-format.md`。

use crate::{Book, Problem, Quest, Reward, Task};
use std::collections::BTreeMap;

/// 同一族升档任务最多几条。
const PER_FAMILY: usize = 2;
/// 数量差到这个倍数，就当成备料任务而不是重复。
const BULK: u32 = 8;
/// 中文说明至少几个字。
const MIN_DESC: usize = 9;
/// 章节到这么多条，才查物品奖励和“用起来”的占比。
const REWARD_FROM: usize = 5;
const USE_FROM: usize = 8;
/// 这个分组的章节不查“用起来”的占比。
const MAINLINE: &str = "主线";

/// 一条完成条件要的东西。持有和合成都算“拿到”，互相算重复。
fn subject(task: &Task) -> String {
    match task.key().split_once(' ') {
        Some(("have" | "craft", keys)) => format!("get {}", sorted(keys)),
        Some((verb, keys)) => format!("{verb} {}", sorted(keys)),
        None => task.key(),
    }
}

fn sorted(keys: &str) -> String {
    let mut list: Vec<&str> = keys.split('|').collect();
    list.sort_unstable();
    list.dedup();
    list.join("|")
}

/// 抹掉 `_t3` 这样的档位号；没有档位号时为 `None`。
fn family(subject: &str) -> Option<String> {
    let mut tiered = false;
    let (verb, keys) = subject.split_once(' ')?;
    let plain: Vec<String> = keys
        .split('|')
        .map(|key| {
            let parts = key.split('_').map(|part| {
                let tier = part.strip_prefix('t').unwrap_or_default();
                let is_tier = !tier.is_empty() && tier.bytes().all(|b| b.is_ascii_digit());
                tiered |= is_tier;
                if is_tier {
                    "t"
                } else {
                    part
                }
            });
            parts.collect::<Vec<_>>().join("_")
        })
        .collect();
    tiered.then(|| format!("{verb} {}", sorted(&plain.join("|"))))
}

fn used(quest: &Quest) -> bool {
    let acts = |t: &Task| !matches!(t, Task::Have { .. } | Task::Craft { .. } | Task::Check {});
    quest.tasks.iter().any(acts)
}

fn gives_items(quest: &Quest) -> bool {
    let item = |r: &Reward| matches!(r, Reward::Item { .. } | Reward::Choice { .. });
    quest.rewards.iter().any(item)
}

/// 标题和说明的毛病。
fn wording(quest: &Quest) -> Option<&'static str> {
    let (zh, en) = (quest.title.get("zh"), quest.title.get("en"));
    let desc = quest.desc.get("zh");
    if zh.is_ascii() || en.contains('_') {
        Some("标题是键名或没写中文")
    } else if en == zh || quest.desc.get("en") == desc {
        Some("标题或说明没写英文")
    } else if desc.chars().count() < MIN_DESC || desc == zh {
        Some("说明太短，要写清解决什么问题、接下来通向哪里")
    } else {
        None
    }
}

fn problem(id: &str, what: String) -> Problem {
    Problem {
        id: id.to_owned(),
        what,
    }
}

impl Book {
    /// 按质量标准查默认任务，只看单条和同一章之内，写任务的人自己就能查全。
    /// 单条的问题记在任务标识上，占比的问题记在章节标识上。和别的章节撞车见 [`Book::clashes`]。
    pub fn quality(&self) -> Vec<Problem> {
        let quests = self.in_order();
        let mut flaws: Vec<Problem> = (quests.iter())
            .filter_map(|q| Some(problem(&q.id, wording(q)?.into())))
            .collect();
        flaws.extend(self.repeats(true));
        let mut report = |id: &str, what: String| flaws.push(problem(id, what));

        for chapter in self.chapters() {
            let own = quests.iter().filter(|q| q.chapter == chapter.id);
            let (mut all, mut items, mut acts, mut supply) = (0, 0, 0, 0);
            for q in own {
                all += 1;
                items += usize::from(gives_items(q));
                match q.repeat_ms {
                    Some(_) => supply += 1,
                    None => acts += usize::from(used(q)),
                }
            }
            // 可重复的供货最多顶一半。
            let acts = acts + supply.min(acts);
            // 主线玩家常常先做先摆，放置只在解锁后计数，不逼人拆了重摆。
            let mainline = chapter.group.get("zh") == MAINLINE;
            if all >= REWARD_FROM && items * 2 < all {
                let what = format!("{all} 条里只有 {items} 条给物品奖励，至少要一半");
                report(&chapter.id, what);
            }
            if !mainline && all >= USE_FROM && acts * 4 < all {
                let what = format!("{all} 条里只有 {acts} 条要把东西用起来，至少要四分之一");
                report(&chapter.id, what);
            }
        }
        flaws
    }

    /// 和别的章节撞车：完成条件重复，或同一族升档合起来超过上限。
    /// 几条线各自都合格，合到一起才会出现，所以和 [`Book::quality`] 分开报。
    pub fn clashes(&self) -> Vec<Problem> {
        self.repeats(false)
    }

    fn in_order(&self) -> Vec<&Quest> {
        let place: BTreeMap<&str, usize> = (self.chapters().iter().enumerate())
            .map(|(i, c)| (c.id.as_str(), i))
            .collect();
        let mut quests: Vec<&Quest> = self.quests().collect();
        quests.sort_by_key(|q| (place.get(q.chapter.as_str()), &q.id));
        quests
    }

    /// 重复和逐档。`within` 为真只报同一章里的，否则只报跨章才出现的。
    fn repeats(&self, within: bool) -> Vec<Problem> {
        let mut found = Vec::new();
        let mut seen: BTreeMap<Vec<String>, Vec<(&Quest, Vec<u32>)>> = BTreeMap::new();
        let mut families: BTreeMap<Vec<String>, Vec<&str>> = BTreeMap::new();
        for q in self.in_order() {
            if q.repeat_ms.is_some() {
                continue;
            }
            let mut goals: Vec<(String, u32)> =
                q.tasks.iter().map(|t| (subject(t), t.target())).collect();
            goals.sort();
            let (what, counts): (Vec<String>, Vec<u32>) = goals.into_iter().unzip();
            if what == ["check"] {
                continue;
            }
            let near = |old: &[u32]| {
                old.iter().zip(&counts).all(|(a, b)| {
                    let (low, high) = (a.min(b), a.max(b));
                    *high < low.saturating_mul(BULK)
                })
            };
            let same = seen.entry(what.clone()).or_default();
            let twins = || same.iter().filter(|(_, old)| near(old)).map(|(o, _)| *o);
            let own = twins().find(|o| o.chapter == q.chapter);
            let other = twins().next().filter(|_| own.is_none());
            if let Some(twin) = if within { own } else { other } {
                found.push(problem(&q.id, format!("完成条件和 {} 重复", twin.id)));
            }
            same.push((q, counts));
            if what.iter().any(|s| family(s).is_some()) {
                let key = what.iter().map(|s| family(s).unwrap_or_else(|| s.clone()));
                let chapters = families.entry(key.collect()).or_default();
                chapters.push(&q.chapter);
                let own = chapters.iter().filter(|c| **c == q.chapter).count() > PER_FAMILY;
                if chapters.len() > PER_FAMILY && own == within {
                    let what = format!("同一族升档任务超过 {PER_FAMILY} 条");
                    found.push(problem(&q.id, what));
                }
            }
        }
        found
    }

    /// 条件不同但可能重叠的任务：一条要的东西，在另一条里只是几样互相顶替之一。只供人看。
    pub fn look_alikes(&self) -> Vec<(&str, &str)> {
        let mut single: BTreeMap<(bool, &str), &str> = BTreeMap::new();
        let mut wide = Vec::new();
        for q in self.quests().filter(|q| q.tasks.len() == 1) {
            let (got, keys) = match &q.tasks[0] {
                Task::Have { item, .. } | Task::Craft { item, .. } => (true, item.all()),
                Task::Place { block, .. } => (false, block.all()),
                _ => continue,
            };
            match keys {
                [one] => {
                    single.entry((got, one.as_str())).or_insert(&q.id);
                }
                _ => wide.push((&q.id, got, keys)),
            }
        }
        let mut pairs = Vec::new();
        for (id, got, keys) in wide {
            let hits = keys.iter().filter_map(|k| single.get(&(got, k.as_str())));
            pairs.extend(hits.map(|other| (id.as_str(), *other)));
        }
        pairs
    }
}
