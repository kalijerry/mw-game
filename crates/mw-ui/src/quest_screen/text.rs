//! 任务书里的文字：语言选择、换行、完成条件和奖励的一行写法。

use mw_items::{ItemId, ItemRegistry};
use mw_quest::{Keys, Task};

use crate::i18n::{item_def_name, tr, tr_args};
use crate::recipe_window::fluid_name;
use crate::widgets::text_width;

/// 章节文件里按 `zh`、`en` 写，界面语言写的是 `zh_cn`、`en_us`。
pub(crate) fn lang(locale: &str) -> &str {
    locale.split(['_', '-']).next().unwrap_or(locale)
}

pub(crate) fn item_label(items: &ItemRegistry, key: &str) -> String {
    items
        .id(key)
        .map_or_else(|| key.to_owned(), |id| item_def_name(items.get(id)))
}

fn any_label(items: &ItemRegistry, keys: &Keys) -> String {
    let names: Vec<String> = keys.all().iter().map(|k| item_label(items, k)).collect();
    names.join(&format!(" {} ", tr("ui.quest.or")))
}

/// 一条完成条件的说明，不带进度。
pub(crate) fn task_label(items: &ItemRegistry, task: &Task) -> String {
    let (key, what) = match task {
        Task::Have { item, .. } => ("ui.quest.task.have", any_label(items, item)),
        Task::Submit { item, .. } => ("ui.quest.task.submit", any_label(items, item)),
        Task::Craft { item, .. } => ("ui.quest.task.craft", any_label(items, item)),
        Task::Place { block, .. } => ("ui.quest.task.place", any_label(items, block)),
        Task::Break { block, .. } => ("ui.quest.task.break", any_label(items, block)),
        Task::Kill { mob, .. } => ("ui.quest.task.kill", any_label(items, mob)),
        Task::Visit { dimension, at, .. } => match at {
            Some([x, z]) => ("ui.quest.task.visit", format!("{dimension} ({x}, {z})")),
            None => ("ui.quest.task.visit", dimension.clone()),
        },
        Task::Signal { key, .. } => match key.split_once(':') {
            Some(("made", item)) => ("ui.quest.task.made", item_label(items, item)),
            Some(("made_fluid", fluid)) => ("ui.quest.task.made_fluid", fluid_name(fluid)),
            _ => ("ui.quest.task.signal", item_label(items, key)),
        },
        Task::Check {} => return tr("ui.quest.task.check"),
    };
    tr_args(key, &[("what", &what)])
}

/// 条件里能查配方的物品。
pub(crate) fn task_item(items: &ItemRegistry, task: &Task) -> Option<ItemId> {
    let keys = match task {
        Task::Have { item, .. } | Task::Submit { item, .. } | Task::Craft { item, .. } => item,
        Task::Place { block, .. } | Task::Break { block, .. } => block,
        _ => return None,
    };
    keys.all().iter().find_map(|k| items.id(k))
}

/// 按估算宽度换行；英文尽量在空格处断开。
pub(crate) fn wrap(text: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut line = String::new();
        for c in part.chars() {
            line.push(c);
            if text_width(&line) <= width || line.chars().count() == 1 {
                continue;
            }
            match line.rfind(' ').filter(|&i| i > 0 && c.is_ascii()) {
                Some(i) => {
                    let rest = line.split_off(i + 1);
                    lines.push(line.trim_end().to_owned());
                    line = rest;
                }
                None => {
                    line.pop();
                    lines.push(std::mem::take(&mut line));
                    line.push(c);
                }
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_words_and_han_text() {
        assert_eq!(wrap("one two three", 56.0), ["one two", "three"]);
        assert_eq!(wrap("一二三四五", 40.0), ["一二三", "四五"]);
        assert!(wrap("abcdefghij", 21.0).iter().all(|l| l.len() <= 3));
    }
}
