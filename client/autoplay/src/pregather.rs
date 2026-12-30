//! 全知模式的整段备料执行入口：先倒推并合并整段配方图需求，再按正常玩家规则一次性采集齐备，
//! 最后沿用同一套配方完成本里程碑目标。

mod plan;
#[cfg(test)]
mod tests;

pub use plan::plan_bundle;

use crate::bot::{Bot, Stuck};
use crate::know::{Book, Way};
use mw_items::ItemRegistry;
use mw_world::{BlockId, BlockRegistry, ToolKind};
use std::collections::{BTreeMap, BTreeSet};

/// 备料阶段找煤的额外时长上限（秒），超时后交由熔炉回退木板。
const COAL_PATIENCE: f64 = 240.0;

/// 计划中的一条叶子采集任务。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeafNeed {
    /// 物品键。
    pub item: String,
    /// 要挖的目标方块。
    pub block: BlockId,
    /// 需要的总件数（含背包/箱子已有，供 `dig_for` 核对）。
    pub want: u32,
    /// 挖掘门槛工具与等级。
    pub req: Option<(ToolKind, u8)>,
}

/// 整段备料计划。
#[derive(Clone, Debug, Default)]
pub struct GatherPlan {
    /// 锁定的非叶子做法：执行阶段优先沿用同一条配方，避免备料与制作对不上。
    pub pinned: BTreeMap<String, Way>,
    /// 合并去重后的叶子采集需求。
    pub leaves: Vec<LeafNeed>,
    /// 本段全部熔炉烧炼合计秒数。
    pub smelt_secs: f64,
    /// 计划中需要但尚未摆放/持有的工位。
    pub stations: BTreeSet<String>,
}

/// 规划阶段读写外部状态的最小上下文（便于纯单元测试注入桩数据）。
pub struct PlanEnv<'a> {
    /// 物品来源表。
    pub book: &'a Book,
    /// 物品表。
    pub items: &'a ItemRegistry,
    /// 查询当前可用数量（背包空闲 + 箱子存货）。
    pub avail: &'a dyn Fn(&str) -> u32,
    /// 查询工位是否已摆放或持有。
    pub has_station: &'a dyn Fn(&str) -> bool,
    /// 查询某类工具当前最高等级。
    pub tool_tier: &'a dyn Fn(ToolKind) -> Option<u8>,
    /// 查询某方块当前已知最近距离；未见返回 `None`。
    pub block_dist: &'a dyn Fn(BlockId) -> Option<f32>,
    /// 查询燃料燃烧时长（秒）。
    pub fuel_burn_secs: &'a dyn Fn(&str) -> Option<f64>,
}

impl Bot {
    /// 执行一个里程碑的目标物品列表；全知模式下先整段备料并锁定配方，失败时解除锁定再回退常规流程。
    pub fn run_goal_items(&mut self, items: &[(&str, u32)], know_all: bool) -> Result<(), Stuck> {
        if know_all {
            self.pregather_goal(items);
        }
        let mut out = Ok(());
        for (item, n) in items {
            let mut res = self.get(item, *n);
            if res.is_err() && !self.late() && !self.pinned.is_empty() {
                self.pinned.clear();
                res = self.get(item, *n);
            }
            if res.is_err() {
                out = res;
                break;
            }
        }
        self.pinned.clear();
        out
    }

    /// 全知模式在里程碑开始前先扫描已载入区块，按配方图合并整段原料、工具与燃料并一次性备齐。
    /// 全程只走正常玩家移动、挖掘、合成与背包操作，不瞬移、不发料。
    pub fn pregather_goal(&mut self, targets: &[(&str, u32)]) {
        if !self.sense.all || self.sky || targets.is_empty() {
            return;
        }
        self.sense.scan_all_loaded(&self.game);
        let me = self.feet();
        let avail = |k: &str| self.free(k).saturating_add(self.stashed(k));
        let has_station = |s: &str| self.placed(s).is_some() || avail(s) > 0;
        let tool_tier = |kind: ToolKind| self.best_tool(kind).map(|(_, t)| t.tier);
        let block_dist = |b: BlockId| self.sense.nearest_dist(b, me);
        let fuel_burn_secs = |k: &str| mw_play::fuel_burn_ms(k).map(|ms| ms as f64 / 1000.0);
        let env = PlanEnv {
            book: &self.book,
            items: &self.items,
            avail: &avail,
            has_station: &has_station,
            tool_tier: &tool_tier,
            block_dist: &block_dist,
            fuel_burn_secs: &fuel_burn_secs,
        };
        let plan = plan_bundle(targets, &env);
        if plan.leaves.is_empty() {
            self.pinned = plan.pinned;
            return;
        }
        let summary: Vec<String> = plan
            .leaves
            .iter()
            .map(|l| format!("{}×{}", l.item, l.want))
            .collect();
        self.diary.note(format!(
            "全知备料：{}（烧炼约 {:.0} 秒）",
            summary.join("、"),
            plan.smelt_secs
        ));
        let mut pre_kept: BTreeMap<String, u32> = BTreeMap::new();
        for leaf in &plan.leaves {
            if self.late() || self.room() < 3 {
                break;
            }
            self.fetch(&leaf.item, leaf.want);
            if self.free(&leaf.item) >= leaf.want {
                continue;
            }
            let tool_req = self
                .game
                .registry()
                .harvest(leaf.block)
                .filter(|r| r.min_tier > 0 || r.kind == ToolKind::Pickaxe)
                .map(|r| (r.kind, r.min_tier))
                .or(leaf.req);
            if let Some((kind, tier)) = tool_req {
                if self.best_tool(kind).is_none_or(|(_, t)| t.tier < tier) {
                    for (k, n) in &pre_kept {
                        self.release(k, *n);
                    }
                    let armed = self.arm(kind, tier, 1);
                    for (k, n) in pre_kept.iter_mut() {
                        *n = self.free(k).min(*n);
                        if *n > 0 {
                            self.keep(k, *n);
                        }
                    }
                    if armed.is_err() {
                        continue;
                    }
                }
            }
            let old_deadline = self.deadline;
            if leaf.item == "coal" {
                self.deadline = old_deadline.min(self.diary.all.total() + COAL_PATIENCE);
            }
            let got = self.dig_for(&leaf.item, leaf.block, leaf.want);
            self.deadline = old_deadline;
            if got.is_ok() {
                let held = self.free(&leaf.item).min(leaf.want);
                if held > 0 {
                    self.keep(&leaf.item, held);
                    *pre_kept.entry(leaf.item.clone()).or_default() += held;
                }
            }
        }
        for (k, n) in pre_kept {
            self.release(&k, n);
        }
        self.pinned = plan.pinned;
    }
}
