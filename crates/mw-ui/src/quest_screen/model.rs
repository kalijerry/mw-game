//! 任务书的只读索引和每个任务当前的标记。书换了才重建索引，进度换了只重算标记。

use mw_quest::{Book, Chapter, Progress, Quest, QuestState};
use std::collections::HashMap;

/// 一个章节里要画的东西。
#[derive(Debug, Default)]
pub(crate) struct ChapterView {
    pub(crate) quests: Vec<usize>,
    /// 本章内的连线：`(前置, 后续)`。
    pub(crate) edges: Vec<(usize, usize)>,
}

/// 按下标访问的整本书。
#[derive(Debug, Default)]
pub(crate) struct Model {
    pub(crate) chapters: Vec<Chapter>,
    pub(crate) views: Vec<ChapterView>,
    pub(crate) quests: Vec<Quest>,
    by_id: HashMap<String, usize>,
}

impl Model {
    pub(crate) fn new(book: &Book) -> Self {
        let chapters = book.chapters().to_vec();
        let quests: Vec<Quest> = book.quests().cloned().collect();
        let by_id: HashMap<String, usize> = quests
            .iter()
            .enumerate()
            .map(|(i, q)| (q.id.clone(), i))
            .collect();
        let at: HashMap<&str, usize> = chapters
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id.as_str(), i))
            .collect();
        let mut views: Vec<ChapterView> = chapters.iter().map(|_| Default::default()).collect();
        for (i, q) in quests.iter().enumerate() {
            let Some(&c) = at.get(q.chapter.as_str()) else {
                continue;
            };
            views[c].quests.push(i);
            for r in &q.requires {
                if let Some(&from) = by_id.get(r) {
                    if quests[from].chapter == q.chapter {
                        views[c].edges.push((from, i));
                    }
                }
            }
        }
        Self {
            chapters,
            views,
            quests,
            by_id,
        }
    }

    pub(crate) fn index(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    pub(crate) fn chapter_of(&self, quest: usize) -> Option<usize> {
        let id = &self.quests.get(quest)?.chapter;
        self.chapters.iter().position(|c| &c.id == id)
    }
}

/// 一个任务现在的标记。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub(crate) state: QuestState,
    pub(crate) claimable: bool,
    /// 写了 `hidden` 且前置还没满足。
    pub(crate) concealed: bool,
}

/// 一个章节的完成数；可选任务不算。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Tally {
    pub(crate) done: usize,
    pub(crate) total: usize,
    pub(crate) claimable: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Marks {
    pub(crate) quests: Vec<Mark>,
    pub(crate) chapters: Vec<Tally>,
}

impl Marks {
    pub(crate) fn new(model: &Model, progress: &Progress, player: u64) -> Self {
        let quests: Vec<Mark> = model
            .quests
            .iter()
            .map(|q| {
                let state = progress.state(q);
                Mark {
                    state,
                    claimable: progress.claimable(q, player),
                    concealed: q.hidden && state == QuestState::Locked,
                }
            })
            .collect();
        let chapters = model
            .views
            .iter()
            .map(|v| {
                let mut t = Tally::default();
                for &i in &v.quests {
                    t.claimable += usize::from(quests[i].claimable);
                    if !model.quests[i].optional && !quests[i].concealed {
                        t.total += 1;
                        t.done += usize::from(progress.rounds(&model.quests[i].id) > 0);
                    }
                }
                t
            })
            .collect();
        Self { quests, chapters }
    }
}
