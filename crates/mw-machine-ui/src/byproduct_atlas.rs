//! 副产物闭环图谱查询。
//!
//! 支持从任意矿石或化工副产一键跳查下游回收/精炼去向，
//! 自动检测闭环循环节点、可能堵线的死端副产，以及流体直连状态。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 资源类别：物品或管道直连流体。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResourceKind {
    /// 固态物品。
    Item,
    /// 管道直连流体。
    Fluid,
}

/// 图谱中的资源引用（物品键或流体键）。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourceRef {
    /// 资源类别。
    pub kind: ResourceKind,
    /// 独立资源键。
    pub key: String,
}

impl ResourceRef {
    /// 构造物品节点。
    pub fn item(key: impl Into<String>) -> Self {
        Self {
            kind: ResourceKind::Item,
            key: key.into(),
        }
    }

    /// 构造流体节点。
    pub fn fluid(key: impl Into<String>) -> Self {
        Self {
            kind: ResourceKind::Fluid,
            key: key.into(),
        }
    }
}

/// 图谱中的一条加工/回收配方节点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByproductEdge {
    /// 配方编号。
    pub recipe_id: u32,
    /// 配方简短说明。
    pub label: String,
    /// 配方输入资源。
    pub inputs: Vec<ResourceRef>,
    /// 配方主产出。
    pub outputs: Vec<ResourceRef>,
    /// 配方副产物。
    pub byproducts: Vec<ResourceRef>,
    /// 是否支持管道直连流体、无需手工搬运容器。
    pub fluid_direct: bool,
}

/// 副产物闭环状态分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopStatus {
    /// 可经由下游加工回流到自身或上游节点，形成闭环。
    ClosedLoop,
    /// 有下游精炼/回收去向，但不构成闭环。
    Refined,
    /// 无下游去向，必须排放或缓存，否则会堵住整条产线。
    DeadEnd,
}

/// 从指定副产物出发的一次跳查结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByproductPath {
    /// 起点副产物。
    pub origin: ResourceRef,
    /// 闭环分类。
    pub status: LoopStatus,
    /// 是否存在会堵线的死端副产。
    pub blocks_line: bool,
    /// 下游路径中是否检测到环。
    pub has_cycle: bool,
    /// 参与环路的节点集合（有序去重）。
    pub cycle_nodes: Vec<ResourceRef>,
    /// 可达的下游配方编号（按广度优先顺序）。
    pub reachable_recipes: Vec<u32>,
    /// 可达的下游回收/精炼步骤说明。
    pub recovery_steps: Vec<String>,
    /// 所有可达配方是否都支持无容器管道直连。
    pub pipe_direct_all: bool,
}

/// 副产物闭环图谱。
#[derive(Clone, Debug, Default)]
pub struct ByproductAtlas {
    recipes: BTreeMap<u32, ByproductEdge>,
    consumers: BTreeMap<ResourceRef, Vec<u32>>,
    byproduct_set: BTreeSet<ResourceRef>,
}

impl ByproductAtlas {
    /// 创建空图谱。
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加一条配方节点并建立副产物/输入索引。
    pub fn add_recipe(&mut self, edge: ByproductEdge) {
        let id = edge.recipe_id;
        for input in &edge.inputs {
            self.consumers.entry(input.clone()).or_default().push(id);
        }
        for bp in &edge.byproducts {
            self.byproduct_set.insert(bp.clone());
        }
        self.recipes.insert(id, edge);
    }

    /// 从配方列表构建图谱。
    pub fn from_recipes(edges: impl IntoIterator<Item = ByproductEdge>) -> Self {
        let mut atlas = Self::new();
        for edge in edges {
            atlas.add_recipe(edge);
        }
        atlas
    }

    /// 核验图谱内所有含流体的配方是否都支持管道直连。
    pub fn all_direct_fluid(&self) -> bool {
        self.recipes.values().all(|r| {
            let has_fluid = r
                .inputs
                .iter()
                .chain(&r.outputs)
                .chain(&r.byproducts)
                .any(|x| x.kind == ResourceKind::Fluid);
            !has_fluid || r.fluid_direct
        })
    }

    /// 一键跳查 `origin` 的回收/精炼去向、环路与堵线风险。
    pub fn lookup(&self, origin: &ResourceRef) -> ByproductPath {
        let mut visited_nodes = BTreeSet::new();
        let mut visited_recipes = BTreeSet::new();
        let mut reachable_recipes = Vec::new();
        let mut recovery_steps = Vec::new();
        let mut queue = VecDeque::new();
        let mut has_dead_end = false;
        let mut pipe_direct_all = true;

        visited_nodes.insert(origin.clone());
        queue.push_back(origin.clone());

        while let Some(node) = queue.pop_front() {
            let Some(next_ids) = self.consumers.get(&node) else {
                has_dead_end = true;
                continue;
            };
            for &rid in next_ids {
                if !visited_recipes.insert(rid) {
                    continue;
                }
                let Some(recipe) = self.recipes.get(&rid) else {
                    continue;
                };
                reachable_recipes.push(rid);
                recovery_steps.push(recipe.label.clone());
                if !recipe.fluid_direct {
                    pipe_direct_all = false;
                }
                for out in recipe.outputs.iter().chain(&recipe.byproducts) {
                    if visited_nodes.insert(out.clone()) {
                        queue.push_back(out.clone());
                    }
                }
            }
        }

        let cycle_nodes = self.find_cycle_nodes_from(origin);
        let has_cycle = !cycle_nodes.is_empty();
        let status = if reachable_recipes.is_empty() {
            LoopStatus::DeadEnd
        } else if has_cycle {
            LoopStatus::ClosedLoop
        } else {
            LoopStatus::Refined
        };
        let blocks_line = status == LoopStatus::DeadEnd || has_dead_end;

        ByproductPath {
            origin: origin.clone(),
            status,
            blocks_line,
            has_cycle,
            cycle_nodes,
            reachable_recipes,
            recovery_steps,
            pipe_direct_all,
        }
    }

    /// 列出所有会直接或间接堵线的副产物。
    pub fn blocking_byproducts(&self) -> Vec<ResourceRef> {
        self.byproduct_set
            .iter()
            .filter(|bp| self.lookup(bp).blocks_line)
            .cloned()
            .collect()
    }

    /// 列出图中所有参与循环的副产物节点。
    pub fn cycle_nodes(&self) -> Vec<ResourceRef> {
        let mut all = BTreeSet::new();
        for bp in &self.byproduct_set {
            for n in self.find_cycle_nodes_from(bp) {
                all.insert(n);
            }
        }
        all.into_iter().collect()
    }

    fn find_cycle_nodes_from(&self, start: &ResourceRef) -> Vec<ResourceRef> {
        let mut state: BTreeMap<ResourceRef, u8> = BTreeMap::new();
        let mut stack = Vec::new();
        let mut found = BTreeSet::new();
        self.dfs_cycle(start, &mut state, &mut stack, &mut found);
        found.into_iter().collect()
    }

    fn dfs_cycle(
        &self,
        node: &ResourceRef,
        state: &mut BTreeMap<ResourceRef, u8>,
        stack: &mut Vec<ResourceRef>,
        found: &mut BTreeSet<ResourceRef>,
    ) {
        state.insert(node.clone(), 1);
        stack.push(node.clone());
        if let Some(rids) = self.consumers.get(node) {
            for &rid in rids {
                let Some(recipe) = self.recipes.get(&rid) else {
                    continue;
                };
                for next in recipe.outputs.iter().chain(&recipe.byproducts) {
                    match state.get(next).copied().unwrap_or(0) {
                        0 => self.dfs_cycle(next, state, stack, found),
                        1 => {
                            if let Some(pos) = stack.iter().position(|n| n == next) {
                                for member in &stack[pos..] {
                                    found.insert(member.clone());
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        stack.pop();
        state.insert(node.clone(), 2);
    }
}

pub use crate::byproduct_examples::typical_byproduct_atlas;
