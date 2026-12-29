//! 任务物多来源提交计划：支持背包与已连接库网合并扣减，优先顺序可配置。

use crate::{Progress, Quest, QuestState, Task};
use std::collections::BTreeMap;

/// 从背包与库网合并扣除时的优先顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmitPriority {
    /// 先扣背包，不足再扣库网。
    BagFirst,
    /// 先扣库网，不足再扣背包。
    NetworkFirst,
}

/// 某条交付条件扣除后仍缺的数量。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmitShortfall {
    /// 条件键名（同 [`Task::key`]）。
    pub task_key: String,
    /// 该条件接受的全部物品键名。
    pub keys: Vec<String>,
    /// 仍缺少的数量。
    pub remaining: u32,
}

/// 一次合并提交的扣减计划。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubmitPlan {
    /// 应从背包扣除的物品与数量。
    pub from_bag: Vec<(String, u32)>,
    /// 应从库网扣除的物品与数量。
    pub from_network: Vec<(String, u32)>,
    /// 扣除后仍未凑齐的交付条件。
    pub shortfalls: Vec<SubmitShortfall>,
    /// 执行此计划后任务是否达成全部条件并完成。
    pub completes: bool,
}

impl SubmitPlan {
    /// 没有任何物品需要扣除。
    pub fn is_empty(&self) -> bool {
        self.from_bag.is_empty() && self.from_network.is_empty()
    }

    /// 本次计划从背包和库网合计扣除的物品总件数。
    pub fn total_taken(&self) -> u32 {
        self.from_bag
            .iter()
            .chain(self.from_network.iter())
            .fold(0u32, |acc, (_, n)| acc.saturating_add(*n))
    }
}

#[derive(Clone, Copy)]
enum Source {
    Bag,
    Network,
}

fn compute_plan(
    progress: &Progress,
    quest: &Quest,
    bag_held: &impl Fn(&str) -> u32,
    net_held: &impl Fn(&str) -> u32,
    priority: SubmitPriority,
) -> (SubmitPlan, Vec<(usize, u32)>) {
    if progress.state(quest) != QuestState::Open {
        return (SubmitPlan::default(), Vec::new());
    }
    let order = match priority {
        SubmitPriority::BagFirst => [Source::Bag, Source::Network],
        SubmitPriority::NetworkFirst => [Source::Network, Source::Bag],
    };
    let mut used_bag: BTreeMap<String, u32> = BTreeMap::new();
    let mut used_net: BTreeMap<String, u32> = BTreeMap::new();
    let mut shortfalls = Vec::new();
    let mut next_counts = Vec::new();

    for (idx, task) in quest.tasks.iter().enumerate() {
        let Task::Submit { item, .. } = task else {
            continue;
        };
        let target = task.target();
        let mut count = progress.count(quest, task);
        for src in order {
            for key in item.all() {
                if count >= target {
                    break;
                }
                let (avail, used) = match src {
                    Source::Bag => {
                        let u = used_bag.get(key).copied().unwrap_or(0);
                        (bag_held(key).saturating_sub(u), &mut used_bag)
                    }
                    Source::Network => {
                        let u = used_net.get(key).copied().unwrap_or(0);
                        (net_held(key).saturating_sub(u), &mut used_net)
                    }
                };
                let take = avail.min(target - count);
                if take > 0 {
                    *used.entry(key.clone()).or_default() += take;
                    count += take;
                }
            }
        }
        next_counts.push((idx, count));
        if count < target {
            shortfalls.push(SubmitShortfall {
                task_key: task.key(),
                keys: item.all().to_vec(),
                remaining: target - count,
            });
        }
    }

    let from_bag: Vec<(String, u32)> = used_bag.into_iter().collect();
    let from_network: Vec<(String, u32)> = used_net.into_iter().collect();
    let took_any = !from_bag.is_empty() || !from_network.is_empty();
    let completes = took_any
        && shortfalls.is_empty()
        && quest
            .tasks
            .iter()
            .all(|t| matches!(t, Task::Submit { .. }) || progress.count(quest, t) >= t.target());
    (
        SubmitPlan {
            from_bag,
            from_network,
            shortfalls,
            completes,
        },
        next_counts,
    )
}

impl Progress {
    /// 只读预演：计算从背包与库网合并扣除的计划，不改动进度。
    ///
    /// 按 `priority` 先耗尽首选来源中所有可接受键的库存，再从次选来源补足；
    /// 同一任务内多条条件引用同一物品键时不会重复扣除。
    pub fn plan_submit(
        &self,
        quest: &Quest,
        bag_held: impl Fn(&str) -> u32,
        net_held: impl Fn(&str) -> u32,
        priority: SubmitPriority,
    ) -> SubmitPlan {
        compute_plan(self, quest, &bag_held, &net_held, priority).0
    }

    /// 执行背包与库网合并提交：按计划推进进度并在条件齐备时结算完成时间。
    ///
    /// 返回的 [`SubmitPlan`] 指明宿主应分别从背包和库网扣除的清单；宿主扣除失败时
    /// 应丢弃本次进度改动。
    pub fn submit_from_sources(
        &mut self,
        quest: &Quest,
        bag_held: impl Fn(&str) -> u32,
        net_held: impl Fn(&str) -> u32,
        priority: SubmitPriority,
        now_ms: u64,
    ) -> SubmitPlan {
        let (mut plan, next_counts) = compute_plan(self, quest, &bag_held, &net_held, priority);
        for (idx, count) in next_counts {
            self.put(quest, &quest.tasks[idx], count);
        }
        plan.completes = !plan.is_empty() && self.settle(quest, now_ms);
        plan
    }
}
