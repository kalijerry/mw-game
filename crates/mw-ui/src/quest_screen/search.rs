//! 按标题、任务标识、说明和所需物品名找任务。索引第一次搜索时建一次。

use mw_items::ItemRegistry;
use mw_quest::Text;

use super::model::Model;
use super::text::{task_item, task_label};

/// 结果最多留这么多，够翻又不拖慢。
const LIMIT: usize = 200;

#[derive(Debug, Default)]
pub(crate) struct Search {
    pub(crate) query: String,
    pub(crate) focused: bool,
    pub(crate) scroll: usize,
    index: Vec<String>,
    hits: Vec<usize>,
}

fn all(text: &Text, out: &mut String) {
    match text {
        Text::One(s) => out.push_str(s),
        Text::Many(map) => map.values().for_each(|s| {
            out.push_str(s);
            out.push('\n');
        }),
    }
    out.push('\n');
}

impl Search {
    pub(crate) fn invalidate(&mut self) {
        self.index.clear();
        self.hits.clear();
        self.query.clear();
    }

    pub(crate) fn active(&self) -> bool {
        !self.query.is_empty()
    }

    pub(crate) fn hits(&self) -> &[usize] {
        &self.hits
    }

    /// 查询词变了以后重新筛。空格隔开的几段都要对上。
    pub(crate) fn run(&mut self, model: &Model, items: &ItemRegistry) {
        self.scroll = 0;
        self.hits.clear();
        if self.query.trim().is_empty() {
            return;
        }
        if self.index.len() != model.quests.len() {
            self.index = model
                .quests
                .iter()
                .map(|q| {
                    let mut s = format!("{}\n", q.id);
                    all(&q.title, &mut s);
                    all(&q.desc, &mut s);
                    for t in &q.tasks {
                        s.push_str(&task_label(items, t));
                        if let Some(id) = task_item(items, t) {
                            s.push_str(&items.get(id).key);
                        }
                        s.push('\n');
                    }
                    s.to_lowercase()
                })
                .collect();
        }
        let words: Vec<String> = self
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        self.hits = self
            .index
            .iter()
            .enumerate()
            .filter(|(_, s)| words.iter().all(|w| s.contains(w)))
            .map(|(i, _)| i)
            .take(LIMIT)
            .collect();
    }
}
