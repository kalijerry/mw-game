//! BOM 求解的循环检测守卫与拓扑汇总构造器。

use std::collections::{BTreeMap, BTreeSet};

use super::{
    BomNode, BomSummary, Catalyst, ContainerRemainder, Craftability, IngredientPool, Leftover,
    RawMaterial, ToolDurability,
};

/// 循环检测守卫：记录当前递归展开路径上的祖先键，命中环路时立即截断。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CycleGuard {
    stack: Vec<String>,
    active: BTreeSet<String>,
}

impl CycleGuard {
    /// 创建空祖先栈。
    pub fn new() -> Self {
        Self::default()
    }

    /// 某资源键是否位于当前展开祖先路径中。
    pub fn contains(&self, key: &str) -> bool {
        self.active.contains(key)
    }

    /// 当前展开深度。
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// 返回从环路起点 `repeated` 到当前栈顶的完整环路键列表。
    pub fn cycle_keys(&self, repeated: &str) -> Vec<String> {
        match self.stack.iter().position(|k| k == repeated) {
            Some(pos) => self.stack[pos..].to_vec(),
            None => vec![repeated.to_owned()],
        }
    }

    /// 压入当前节点；若已在祖先栈中则返回环路键列表而不修改栈。
    pub fn enter(&mut self, key: String) -> Result<(), Vec<String>> {
        if self.active.contains(&key) {
            return Err(self.cycle_keys(&key));
        }
        self.active.insert(key.clone());
        self.stack.push(key);
        Ok(())
    }

    /// 弹出栈顶节点。
    pub fn leave(&mut self) {
        if let Some(key) = self.stack.pop() {
            self.active.remove(&key);
        }
    }
}

pub(crate) struct RollupInput<'a> {
    pub pool: &'a IngredientPool,
    pub roots: Vec<String>,
    pub nodes: BTreeMap<String, BomNode>,
    pub deps: BTreeMap<String, BTreeSet<String>>,
    pub held_consumed: BTreeMap<String, u64>,
    pub leftover_pool: BTreeMap<String, u64>,
    pub raw_need: BTreeMap<String, u64>,
    pub catalysts: BTreeSet<String>,
    pub remainders: BTreeMap<String, u64>,
    pub durability: BTreeMap<String, u64>,
    pub stations: BTreeSet<String>,
    pub total_time_ms: u64,
    pub total_energy: u64,
}

impl<'a> RollupInput<'a> {
    pub(crate) fn new(pool: &'a IngredientPool) -> Self {
        Self {
            pool,
            roots: Vec::new(),
            nodes: BTreeMap::new(),
            deps: BTreeMap::new(),
            held_consumed: BTreeMap::new(),
            leftover_pool: BTreeMap::new(),
            raw_need: BTreeMap::new(),
            catalysts: BTreeSet::new(),
            remainders: BTreeMap::new(),
            durability: BTreeMap::new(),
            stations: BTreeSet::new(),
            total_time_ms: 0,
            total_energy: 0,
        }
    }
}

pub(crate) fn finalize(input: RollupInput<'_>) -> BomSummary {
    let mut visited = BTreeSet::new();
    let mut order = Vec::new();
    for root in &input.roots {
        collect_topo(root, &input.deps, &mut visited, &mut order);
    }
    for key in input.nodes.keys() {
        collect_topo(key, &input.deps, &mut visited, &mut order);
    }
    let nodes: Vec<BomNode> = order
        .into_iter()
        .filter_map(|k| input.nodes.get(&k).cloned())
        .collect();
    let raw_materials: Vec<RawMaterial> = input
        .raw_need
        .into_iter()
        .map(|(item_key, need)| {
            let used_held = input.held_consumed.get(&item_key).copied().unwrap_or(0);
            let have = input.pool.total(&item_key).saturating_sub(used_held);
            RawMaterial {
                item_key,
                need,
                have,
                deficit: need.saturating_sub(have),
            }
        })
        .collect();
    let leftovers: Vec<Leftover> = input
        .leftover_pool
        .into_iter()
        .filter(|&(_, c)| c > 0)
        .map(|(item_key, count)| Leftover { item_key, count })
        .collect();
    let catalysts: Vec<Catalyst> = input
        .catalysts
        .into_iter()
        .map(|item_key| {
            let have = input.pool.total(&item_key);
            Catalyst {
                item_key,
                required: 1,
                have,
                missing: have < 1,
            }
        })
        .collect();
    let remainders: Vec<ContainerRemainder> = input
        .remainders
        .into_iter()
        .filter(|&(_, c)| c > 0)
        .map(|(item_key, count)| ContainerRemainder { item_key, count })
        .collect();
    let durability_costs: Vec<ToolDurability> = input
        .durability
        .into_iter()
        .filter(|&(_, w)| w > 0)
        .map(|(tool_key, wear_needed)| {
            let remaining_have = input.pool.tool_durability(&tool_key);
            let shortage = wear_needed.saturating_sub(remaining_have);
            ToolDurability {
                tool_key,
                wear_needed,
                remaining_have,
                shortage,
                insufficient: shortage > 0,
            }
        })
        .collect();
    let any_missing = raw_materials.iter().any(|r| r.deficit > 0)
        || catalysts.iter().any(|c| c.missing)
        || durability_costs.iter().any(|d| d.insufficient);
    let root_set: BTreeSet<&str> = input.roots.iter().map(String::as_str).collect();
    let needs_chain = nodes
        .iter()
        .any(|n| n.runs > 0 && !root_set.contains(n.item_key.as_str()));
    let craftability = if any_missing {
        Craftability::Missing
    } else if needs_chain {
        Craftability::ReadyChain
    } else {
        Craftability::ReadyDirect
    };
    let all_cycles: BTreeSet<String> = nodes
        .iter()
        .flat_map(|n| n.cycle_keys.iter().cloned())
        .collect();
    let cycle_broken = nodes.iter().any(|n| n.cycle_broken);
    let has_unresolved = nodes.iter().any(|n| n.unresolved);
    BomSummary {
        nodes,
        raw_materials,
        leftovers,
        catalysts,
        remainders,
        durability_costs,
        stations_required: input.stations,
        total_time_ms: input.total_time_ms,
        total_energy: input.total_energy,
        craftability,
        cycle_broken,
        cycle_keys: all_cycles.into_iter().collect(),
        has_unresolved,
    }
}

fn collect_topo(
    key: &str,
    deps: &BTreeMap<String, BTreeSet<String>>,
    visited: &mut BTreeSet<String>,
    order: &mut Vec<String>,
) {
    if !visited.insert(key.to_owned()) {
        return;
    }
    if let Some(children) = deps.get(key) {
        for child in children {
            collect_topo(child, deps, visited, order);
        }
    }
    order.push(key.to_owned());
}
