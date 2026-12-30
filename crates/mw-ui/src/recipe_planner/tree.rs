//! 递归配方树展开：支持多替代配方切换、环状副产配方检测与深度上限保护。

use std::collections::BTreeMap;

use mw_items::bom::IngredientPool;
use serde::{Deserialize, Serialize};

use super::catalog::{PlannerCatalog, PlannerRecipe, PlannerRes};

/// 默认最大递归展开深度。
pub const DEFAULT_MAX_DEPTH: usize = 16;

/// 配方树展开选项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanOptions {
    /// 替代配方覆盖表：资源 `pool_key` -> 选中的 `recipe_id`。
    pub recipe_overrides: BTreeMap<String, String>,
    /// 为 `true` 时先抵扣库存池中已有的中间产物（目标本身不抵扣）。
    pub reuse_held_stock: bool,
    /// 最大递归展开深度，防止极端深树耗尽栈。
    pub max_depth: usize,
}

impl Default for PlanOptions {
    fn default() -> Self {
        Self {
            recipe_overrides: BTreeMap::new(),
            reuse_held_stock: true,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }
}

/// 树中由子节点指向父节点的一条投入边。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanEdge {
    /// 输入节点在 [`PlanTree::nodes`] 中的下标。
    pub child: usize,
    /// 本步骤总消耗量（`parent.runs * per_run`）。
    pub amount: u64,
    /// 是否触发环路阻断。
    pub cycle_blocked: bool,
}

/// 配方树中的单个节点。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanNode {
    /// 稳定路径标识（用于折叠与勾选状态持久化）。
    pub path: String,
    /// 节点对应资源。
    pub res: PlannerRes,
    /// 距离根目标的深度（根为 0）。
    pub depth: usize,
    /// 当前选中的配方标识；`None` 表示直接备料或被阻断。
    pub recipe_id: Option<String>,
    /// 可切换的全部替代配方标识。
    pub alternatives: Vec<String>,
    /// 配方站标识。
    pub station: Option<String>,
    /// 该节点所需的设备等级。
    pub min_tier: u8,
    /// 需求总量。
    pub gross_need: u64,
    /// 从库存池抵扣的已有数量。
    pub used_stock: u64,
    /// 净需生产量（或叶子净缺口）。
    pub net_need: u64,
    /// 配方执行次数。
    pub runs: u64,
    /// 实际产出量（`runs * yield`）。
    pub produced: u64,
    /// 本节点产生的副产物总表。
    pub byproducts: Vec<(PlannerRes, u64)>,
    /// 单次耗时（游戏毫秒）。
    pub time_ms: u32,
    /// 单次能耗。
    pub energy: u32,
    /// 是否因环状配方或副产回环被阻断。
    pub cycle_blocked: bool,
    /// 若被阻断，记录触发时的环路资源键序列。
    pub cycle_path: Vec<String>,
    /// 是否因超出 `max_depth` 停止继续展开。
    pub depth_limited: bool,
    /// 是否为叶子节点（无配方、被阻断或达到深度上限）。
    pub is_leaf: bool,
    /// 子输入边列表。
    pub edges: Vec<PlanEdge>,
}

/// 展开后的完整配方树。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanTree {
    /// 节点数组；下标 `0` 始终为根目标。
    pub nodes: Vec<PlanNode>,
    /// 最大实际展开深度。
    pub max_depth_reached: usize,
    /// 是否存在任一环状阻断节点。
    pub has_cycle: bool,
    /// 触发阻断的所有去重环路键序列。
    pub cycle_paths: Vec<Vec<String>>,
}

struct Builder<'a> {
    catalog: &'a PlannerCatalog,
    pool: &'a IngredientPool,
    opts: &'a PlanOptions,
    nodes: Vec<PlanNode>,
    stack: Vec<String>,
    max_depth_reached: usize,
    cycle_paths: Vec<Vec<String>>,
}

impl<'a> Builder<'a> {
    fn pick_recipe(&self, pool_key: &str) -> (Option<&'a PlannerRecipe>, Vec<String>) {
        let makers = self.catalog.makers_for(pool_key);
        let alternatives: Vec<String> = makers.iter().map(|r| r.id.clone()).collect();
        if let Some(wanted) = self.opts.recipe_overrides.get(pool_key) {
            if let Some(r) = makers.iter().copied().find(|r| &r.id == wanted) {
                return (Some(r), alternatives);
            }
        }
        (makers.first().copied(), alternatives)
    }

    fn expand(&mut self, res: PlannerRes, gross_need: u64, depth: usize, path: String) -> usize {
        self.max_depth_reached = self.max_depth_reached.max(depth);
        let key = res.pool_key();
        let (recipe, alternatives) = self.pick_recipe(&key);
        let idx = self.nodes.len();
        self.nodes.push(PlanNode {
            path: path.clone(),
            res,
            depth,
            recipe_id: None,
            alternatives,
            station: None,
            min_tier: 0,
            gross_need,
            used_stock: 0,
            net_need: gross_need,
            runs: 0,
            produced: 0,
            byproducts: Vec::new(),
            time_ms: 0,
            energy: 0,
            cycle_blocked: false,
            cycle_path: Vec::new(),
            depth_limited: false,
            is_leaf: true,
            edges: Vec::new(),
        });

        // 检测直接环路（祖先栈已包含当前资源）。
        if let Some(pos) = self.stack.iter().position(|k| k == &key) {
            let mut cyc = self.stack[pos..].to_vec();
            cyc.push(key);
            self.nodes[idx].cycle_blocked = true;
            self.nodes[idx].cycle_path = cyc.clone();
            if !self.cycle_paths.contains(&cyc) {
                self.cycle_paths.push(cyc);
            }
            return idx;
        }

        // 仅对中间加工节点抵扣已有库存（根目标不抵扣；叶节点统一在总账阶段扣减并算净缺口）。
        let is_intermediate = depth > 0 && recipe.is_some() && depth < self.opts.max_depth;
        let used_stock = if is_intermediate && self.opts.reuse_held_stock {
            self.pool.total(&key).min(gross_need)
        } else {
            0
        };
        let net_need = gross_need.saturating_sub(used_stock);
        self.nodes[idx].used_stock = used_stock;
        self.nodes[idx].net_need = net_need;

        if depth >= self.opts.max_depth {
            if recipe.is_some() {
                self.nodes[idx].depth_limited = true;
            }
            return idx;
        }

        let Some(r) = recipe else {
            return idx;
        };
        let out_amt = r.output.1.max(1);
        let runs = net_need.div_ceil(out_amt);
        let produced = runs.saturating_mul(out_amt);
        let byproducts = r
            .byproducts
            .iter()
            .map(|(b_res, b_amt)| (b_res.clone(), runs.saturating_mul(*b_amt)))
            .collect();

        self.nodes[idx].recipe_id = Some(r.id.clone());
        self.nodes[idx].station = Some(r.station.clone());
        self.nodes[idx].min_tier = r.min_tier;
        self.nodes[idx].runs = runs;
        self.nodes[idx].produced = produced;
        self.nodes[idx].byproducts = byproducts;
        self.nodes[idx].time_ms = r.time_ms;
        self.nodes[idx].energy = r.energy;
        self.nodes[idx].is_leaf = false;

        if runs == 0 {
            return idx;
        }

        self.stack.push(key);
        let mut edges = Vec::with_capacity(r.inputs.len());
        for (slot, (in_res, in_amt)) in r.inputs.iter().enumerate() {
            let need = runs.saturating_mul(*in_amt);
            let child_path = format!("{path}/{slot}:{}", in_res.pool_key());
            let child_idx = self.expand(in_res.clone(), need, depth + 1, child_path);
            let blocked = self.nodes[child_idx].cycle_blocked;
            edges.push(PlanEdge {
                child: child_idx,
                amount: need,
                cycle_blocked: blocked,
            });
        }
        self.stack.pop();
        self.nodes[idx].edges = edges;
        idx
    }
}

/// 按目标资源与数量展开确定性递归配方树。
pub fn build_plan_tree(
    catalog: &PlannerCatalog,
    target: PlannerRes,
    count: u64,
    pool: &IngredientPool,
    opts: &PlanOptions,
) -> PlanTree {
    let root_path = target.pool_key();
    let mut builder = Builder {
        catalog,
        pool,
        opts,
        nodes: Vec::new(),
        stack: Vec::new(),
        max_depth_reached: 0,
        cycle_paths: Vec::new(),
    };
    builder.expand(target, count.max(1), 0, root_path);
    let has_cycle = !builder.cycle_paths.is_empty();
    PlanTree {
        nodes: builder.nodes,
        max_depth_reached: builder.max_depth_reached,
        has_cycle,
        cycle_paths: builder.cycle_paths,
    }
}
