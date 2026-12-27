//! 按主题分的内容登记文件 `data/topics/<主题>.json`：新名字、停用键和废料处理名单。
//!
//! 每个主题只写自己的文件，几条线同时加内容时不会改到同一处。格式见
//! `data/topics/README.md`。读取时并进各主表，同一个键登记两次就报错。

use std::{collections::BTreeMap, sync::OnceLock};

use serde::Deserialize;

/// `build.rs` 拼好的全部主题文件：每份前面是记录分隔符、文件名、单元分隔符。
const FILES: &str = include_str!(concat!(env!("OUT_DIR"), "/topics.txt"));

fn files() -> Vec<(&'static str, &'static str)> {
    let parts = FILES.split('\u{1e}').skip(1);
    parts.filter_map(|part| part.split_once('\u{1f}')).collect()
}

/// 一个主题文件的内容，也是合并后的总表。
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Topic {
    /// 物品键到中文显示名。
    pub names: BTreeMap<String, String>,
    /// 不再登记成物品的键。
    pub retired: Vec<String>,
    /// 停用且连方块形态也不登记的键。
    pub unbuilt: Vec<String>,
    /// 火炬烧掉的气体和油类。
    pub flare: Vec<String>,
    /// 废料处理炉处理的废液。
    pub dump_fluids: Vec<String>,
    /// 废料处理炉处理的固体。
    pub dump_items: Vec<String>,
}

/// 全部主题文件合并后的总表。
pub(crate) fn all() -> &'static Topic {
    static ALL: OnceLock<Topic> = OnceLock::new();
    ALL.get_or_init(|| merge(&files()).unwrap_or_else(|error| panic!("{error}")))
}

/// 名称、停用、废料处理三类各自不许重复登记。
fn merge(files: &[(&str, &str)]) -> Result<Topic, String> {
    let mut all = Topic::default();
    let mut seen = BTreeMap::new();
    for (file, text) in files {
        let topic: Topic =
            serde_json::from_str(text).map_err(|error| format!("data/topics/{file}：{error}"))?;
        let keys = (topic.names.keys().map(|key| ("名称", key)))
            .chain(topic.retired.iter().map(|key| ("停用", key)))
            .chain(topic.unbuilt.iter().map(|key| ("停用", key)))
            .chain(topic.flare.iter().map(|key| ("废料处理", key)))
            .chain(topic.dump_fluids.iter().map(|key| ("废料处理", key)))
            .chain(topic.dump_items.iter().map(|key| ("废料处理", key)));
        for (kind, key) in keys {
            if let Some(first) = seen.insert((kind, key.clone()), *file) {
                return Err(format!("{kind}键 {key} 重复：{first} 与 {file}"));
            }
        }
        all.names.extend(topic.names);
        all.retired.extend(topic.retired);
        all.unbuilt.extend(topic.unbuilt);
        all.flare.extend(topic.flare);
        all.dump_fluids.extend(topic.dump_fluids);
        all.dump_items.extend(topic.dump_items);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_topics_cannot_register_the_same_key() {
        let one = r#"{"names": {"a": "甲"}, "retired": ["b"]}"#;
        let two = r#"{"unbuilt": ["b"]}"#;
        let error = merge(&[("one.json", one), ("two.json", two)]).unwrap_err();
        assert_eq!(error, "停用键 b 重复：one.json 与 two.json");
        // 同一个键有名字又停用是正常的。
        assert!(merge(&[("one.json", r#"{"names": {"b": "乙"}, "retired": ["b"]}"#)]).is_ok());
    }

    /// 主题文件和主表之间也不许重复。
    #[test]
    fn topics_do_not_repeat_the_main_tables() {
        assert!(crate::shard_names::len() >= all().names.len());
        crate::disposal::recipes().expect("废料处理名单");
        let mut seen = std::collections::BTreeSet::new();
        for key in crate::shard_items::retired_keys() {
            assert!(seen.insert(key.clone()), "停用键 {key} 重复登记");
        }
    }
}
