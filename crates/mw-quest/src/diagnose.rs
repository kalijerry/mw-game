//! 卡关与前置缺失自检报告：列出未完成前置、未达成条件及建议跳转的配方/信号目标。

use crate::{Book, Progress, QuestState, Task};
use mw_coord::Coord;

/// 从任务条件提取的配方查表或目标跳转键。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JumpTarget {
    /// 物品键名（如 `iron_ingot`）。
    Item(String),
    /// 流体键名（如 `sulfur_dioxide`）。
    Fluid(String),
    /// 方块键名。
    Block(String),
    /// 生物键名。
    Mob(String),
    /// 维度与可选水平目标坐标（64 位 `Coord`）。
    Dimension {
        /// 维度键名。
        dimension: String,
        /// 目标水平坐标 `[x, z]`。
        at: Option<[Coord; 2]>,
        /// 判定半径（格）。
        radius: u32,
    },
    /// 无法归为物品/流体的信号键名。
    Signal(String),
}

/// 单条未达成条件的缺口详情。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskGap {
    /// 条件键名（同 [`Task::key`]）。
    pub task_key: String,
    /// 当前已完成数量。
    pub current: u32,
    /// 目标数量。
    pub target: u32,
    /// 还差多少。
    pub remaining: u32,
    /// 建议跳转的目标键列表；`Keys::Any` 会列出全部可接受键。
    pub targets: Vec<JumpTarget>,
}

/// 一个任务的卡关与前置自检报告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestDiagnostic {
    /// 任务标识。
    pub quest_id: String,
    /// 任务当前状态。
    pub state: QuestState,
    /// 尚未完成的前置任务标识列表。
    pub missing_requires: Vec<String>,
    /// 解锁还需再完成几个前置任务（考虑 `need` 阈值）。
    pub requires_needed: usize,
    /// 尚未达成的完成条件列表。
    pub incomplete_tasks: Vec<TaskGap>,
}

impl QuestDiagnostic {
    /// 是否处于被前置卡住的锁定状态。
    pub fn is_blocked(&self) -> bool {
        self.state == QuestState::Locked
    }
}

/// 解析一条信号键对应的跳转目标。
///
/// 按 `docs/guides/quest-format.md` 的约定：
/// - `made_fluid:<流体>` 或 `made_fluid:<流体>/<用料>` → [`JumpTarget::Fluid`]
/// - `made:<物品>` 或 `made:<物品>/<用料>` → [`JumpTarget::Item`]
/// - 其他 → [`JumpTarget::Signal`]
fn signal_target(key: &str) -> JumpTarget {
    if let Some(rest) = key.strip_prefix("made_fluid:") {
        let fluid = rest.split('/').next().unwrap_or(rest);
        if !fluid.is_empty() {
            return JumpTarget::Fluid(fluid.to_owned());
        }
    }
    if let Some(rest) = key.strip_prefix("made:") {
        let item = rest.split('/').next().unwrap_or(rest);
        if !item.is_empty() {
            return JumpTarget::Item(item.to_owned());
        }
    }
    JumpTarget::Signal(key.to_owned())
}

/// 从单条任务条件提取可供界面直跳配方树或算料规划器的目标键列表。
pub fn task_targets(task: &Task) -> Vec<JumpTarget> {
    match task {
        Task::Have { item, .. } | Task::Submit { item, .. } | Task::Craft { item, .. } => item
            .all()
            .iter()
            .map(|k| JumpTarget::Item(k.clone()))
            .collect(),
        Task::Place { block, .. } | Task::Break { block, .. } => block
            .all()
            .iter()
            .map(|k| JumpTarget::Block(k.clone()))
            .collect(),
        Task::Kill { mob, .. } => mob
            .all()
            .iter()
            .map(|k| JumpTarget::Mob(k.clone()))
            .collect(),
        Task::Visit {
            dimension,
            at,
            radius,
        } => vec![JumpTarget::Dimension {
            dimension: dimension.clone(),
            at: *at,
            radius: *radius,
        }],
        Task::Signal { key, .. } => vec![signal_target(key)],
        Task::Check {} => Vec::new(),
    }
}

/// 生成指定任务的卡关与前置缺失自检报告；任务不存在时返回 `None`。
pub fn diagnose_quest(book: &Book, progress: &Progress, quest_id: &str) -> Option<QuestDiagnostic> {
    let quest = book.quest(quest_id)?;
    let state = progress.state(quest);
    let missing_requires: Vec<String> = quest
        .requires
        .iter()
        .filter(|r| progress.rounds(r) == 0)
        .cloned()
        .collect();
    let all = quest.requires.len();
    let met = all.saturating_sub(missing_requires.len());
    let want = quest.need.map_or(all, |n| (n as usize).min(all));
    let requires_needed = if progress.rounds(&quest.id) > 0 {
        0
    } else {
        want.saturating_sub(met)
    };
    let incomplete_tasks = quest
        .tasks
        .iter()
        .filter_map(|task| {
            let target = task.target();
            let current = progress.count(quest, task);
            (current < target).then(|| TaskGap {
                task_key: task.key(),
                current,
                target,
                remaining: target - current,
                targets: task_targets(task),
            })
        })
        .collect();
    Some(QuestDiagnostic {
        quest_id: quest.id.clone(),
        state,
        missing_requires,
        requires_needed,
        incomplete_tasks,
    })
}
