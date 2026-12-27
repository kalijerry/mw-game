//! 把任务书写成表，放进仓库给人逐条过目。

use crate::{Book, Chapter, Keys, Reward, Task};
use std::fmt::Write;

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn task_text(task: &Task, name: &dyn Fn(&str) -> String) -> String {
    let any = |k: &Keys| {
        k.all()
            .iter()
            .map(|k| name(k))
            .collect::<Vec<_>>()
            .join(" 或 ")
    };
    let n = task.target();
    match task {
        Task::Have { item, .. } => format!("持有 {} ×{n}", any(item)),
        Task::Submit { item, .. } => format!("交付 {} ×{n}", any(item)),
        Task::Craft { item, .. } => format!("合成 {} ×{n}", any(item)),
        Task::Place { block, .. } => format!("放置 {} ×{n}", any(block)),
        Task::Break { block, .. } => format!("挖掘 {} ×{n}", any(block)),
        Task::Kill { mob, .. } => format!("击败 {} ×{n}", any(mob)),
        Task::Visit { dimension, .. } => format!("抵达 {}", name(dimension)),
        Task::Signal { key, .. } => match key.split_once(':') {
            Some((kind @ ("made" | "made_fluid"), rest)) => {
                let (out, with) = match rest.split_once('/') {
                    Some((out, used)) => (out, format!("，用{}", name(used))),
                    None => (rest, String::new()),
                };
                match kind {
                    "made" => format!("机器产出 {} ×{n}{with}", name(out)),
                    _ => format!("机器产出 {out} {n} 毫升{with}"),
                }
            }
            _ => format!("{} ×{n}", name(key)),
        },
        Task::Check {} => "确认".into(),
    }
}

fn reward_text(reward: &Reward, name: &dyn Fn(&str) -> String) -> String {
    match reward {
        Reward::Item { item, count } => format!("{} ×{count}", name(item)),
        Reward::Xp { amount } => format!("经验 {amount}"),
        Reward::Coins { amount } => format!("工分 {amount}"),
        Reward::Choice { options } => {
            let list: Vec<_> = (options.iter())
                .map(|s| format!("{} ×{}", name(&s.item), s.count))
                .collect();
            format!("任选：{}", list.join(" / "))
        }
    }
}

impl Book {
    /// 一个章节的 Markdown 表；`name` 把键名换成给人看的名字。
    pub fn table(&self, chapter: &Chapter, name: &dyn Fn(&str) -> String) -> String {
        let mut quests: Vec<_> = self.quests().filter(|q| q.chapter == chapter.id).collect();
        // 按节点图从左到右，读表时前置在前。
        quests.sort_by_key(|q| (q.pos, &q.id));
        let mut out = format!(
            "# {}（{}）\n\n共 {} 个任务。本文件由任务数据生成，不要手改。\n\n\
             | 任务 | 标题 | 前置 | 完成条件 | 奖励 |\n| --- | --- | --- | --- | --- |\n",
            chapter.title.get("zh"),
            chapter.id,
            quests.len(),
        );
        for q in quests {
            let tasks: Vec<_> = q.tasks.iter().map(|t| task_text(t, name)).collect();
            let rewards: Vec<_> = q.rewards.iter().map(|r| reward_text(r, name)).collect();
            let optional = if q.optional { "（可选）" } else { "" };
            // 写进 String 不会失败。
            let _ = writeln!(
                out,
                "| {} | {}{optional} | {} | {} | {} |",
                q.id,
                cell(q.title.get("zh")),
                q.requires.join("、"),
                cell(&tasks.join("；")),
                cell(&rewards.join("；")),
            );
        }
        out
    }
}
