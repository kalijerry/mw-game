//! 一层章节文件：默认内容与自定义改动用同一种写法，游戏内编辑改的也是它。

use crate::{Chapter, Quest};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// 一层内容。后面的层按标识覆盖前面的层。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Layer {
    /// 丢掉前面所有层的内容，从这一层重新开始。
    pub drop_defaults: bool,
    /// 删掉前面层里的章节或任务；删章节连同它的任务。
    pub remove: BTreeSet<String>,
    /// 新增或整条替换的章节。
    pub chapters: Vec<Chapter>,
    /// 新增或整条替换的任务。
    pub quests: Vec<Quest>,
}

fn upsert<T>(list: &mut Vec<T>, item: T, id: impl Fn(&T) -> &str) {
    match list.iter().position(|old| id(old) == id(&item)) {
        Some(at) => list[at] = item,
        None => list.push(item),
    }
}

impl Layer {
    /// 读打包在一起的多个章节文件：`[[包, 文件名, 文件内容], …]`。出错时说清是哪个文件。
    pub fn from_bundle(text: &str) -> Result<Vec<(String, Self)>, String> {
        let files: Vec<(String, String, serde_json::Value)> =
            serde_json::from_str(text).map_err(|e| e.to_string())?;
        files
            .into_iter()
            .map(|(pack, file, value)| {
                let layer =
                    serde_json::from_value(value).map_err(|e| format!("{pack}/{file}：{e}"))?;
                Ok((pack, layer))
            })
            .collect()
    }

    /// 读一个章节文件。认不出的字段按写错处理。
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    /// 写成章节文件。
    pub fn to_json(&self) -> String {
        // 只含字符串键和整数，序列化不会失败。
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// 把同一层拆开写的另一个文件并进来。
    pub fn absorb(&mut self, other: Layer) {
        self.drop_defaults |= other.drop_defaults;
        self.remove.extend(other.remove);
        self.chapters.extend(other.chapters);
        self.quests.extend(other.quests);
    }

    /// 编辑：新增或替换一个章节。
    pub fn set_chapter(&mut self, chapter: Chapter) {
        self.remove.remove(&chapter.id);
        upsert(&mut self.chapters, chapter, |c| &c.id);
    }

    /// 编辑：新增或替换一个任务。
    pub fn set_quest(&mut self, quest: Quest) {
        self.remove.remove(&quest.id);
        upsert(&mut self.quests, quest, |q| &q.id);
    }

    /// 编辑：删除一个章节或任务。默认内容和本层自己加的都删得掉。
    pub fn delete(&mut self, id: &str) {
        self.chapters.retain(|c| c.id != id);
        self.quests.retain(|q| q.id != id && q.chapter != id);
        self.remove.insert(id.to_owned());
    }

    /// 编辑：撤销本层对某个标识的改动和删除，回到默认。
    pub fn restore(&mut self, id: &str) {
        self.remove.remove(id);
        self.chapters.retain(|c| c.id != id);
        self.quests.retain(|q| q.id != id);
    }
}
