//! 事件到任务的索引：挖一块方块只看盯着这种方块的任务，不扫全书。

use crate::{Event, Keys, Quest, Task};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Craft,
    Place,
    Break,
    Kill,
    Visit,
    Signal,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Index {
    by_key: BTreeMap<Kind, BTreeMap<String, Vec<String>>>,
    holding: Vec<String>,
}

impl Index {
    pub(crate) fn new<'a>(quests: impl Iterator<Item = &'a Quest>) -> Self {
        let mut index = Index::default();
        for q in quests {
            for task in &q.tasks {
                let (kind, keys): (Kind, &[String]) = match task {
                    Task::Craft { item, .. } => (Kind::Craft, item.all()),
                    Task::Place { block, .. } => (Kind::Place, block.all()),
                    Task::Break { block, .. } => (Kind::Break, block.all()),
                    Task::Kill { mob, .. } => (Kind::Kill, Keys::all(mob)),
                    Task::Visit { dimension, .. } => (Kind::Visit, std::slice::from_ref(dimension)),
                    Task::Signal { key, .. } => (Kind::Signal, std::slice::from_ref(key)),
                    Task::Have { .. } => {
                        push(&mut index.holding, &q.id);
                        continue;
                    }
                    Task::Submit { .. } | Task::Check {} => continue,
                };
                let map = index.by_key.entry(kind).or_default();
                for key in keys {
                    push(map.entry(key.clone()).or_default(), &q.id);
                }
            }
        }
        index
    }

    /// 盯着这个事件的任务。
    pub(crate) fn watching(&self, event: &Event<'_>) -> &[String] {
        let (kind, key) = match *event {
            Event::Crafted(k, _) => (Kind::Craft, k),
            Event::Placed(k) => (Kind::Place, k),
            Event::Broke(k) => (Kind::Break, k),
            Event::Killed(k) => (Kind::Kill, k),
            Event::At(d, _) => (Kind::Visit, d),
            Event::Signal(k, _) => (Kind::Signal, k),
        };
        self.by_key
            .get(&kind)
            .and_then(|m| m.get(key))
            .map_or(&[], Vec::as_slice)
    }

    /// 有“持有”条件的任务。
    pub(crate) fn holding(&self) -> &[String] {
        &self.holding
    }
}

// 任务按标识顺序进来，同一任务的重复只会挨着。
fn push(list: &mut Vec<String>, id: &str) {
    if list.last().is_none_or(|last| last != id) {
        list.push(id.to_owned());
    }
}
