//! 确定性多目标 BOM DAG 求解器：展开、中间品扣减、跨分支余料池与规则累加。

use std::collections::BTreeMap;

use super::rollup::{finalize, CycleGuard, RollupInput};
use super::rules::{add_count, choose_way, group_targets, Choice};
use super::{BomNode, BomOptions, BomRules, BomSummary, BomTarget, IngredientPool, ProcessKind};
use crate::bookmark::{PreferredRecipe, RecipeGroup};
use crate::flow::FlowBook;
use crate::ItemRegistry;

/// 求解整个 [`RecipeGroup`]（自动应用 `batch_multiplier`）。
pub fn solve_group(
    book: &FlowBook,
    items: &ItemRegistry,
    group: &RecipeGroup,
    preferred: &PreferredRecipe,
    pool: &IngredientPool,
    options: BomOptions,
) -> BomSummary {
    let rules = BomRules::default();
    solve_group_with_rules(book, items, group, preferred, pool, options, &rules)
}

/// 带附加催化剂/容器返还/工具耐久规则求解整个 [`RecipeGroup`]。
pub fn solve_group_with_rules(
    book: &FlowBook,
    items: &ItemRegistry,
    group: &RecipeGroup,
    preferred: &PreferredRecipe,
    pool: &IngredientPool,
    options: BomOptions,
    rules: &BomRules,
) -> BomSummary {
    let targets = group_targets(group);
    solve_targets_with_rules(book, items, &targets, preferred, pool, options, rules)
}

/// 求解一组多目标需求。
pub fn solve_targets(
    book: &FlowBook,
    items: &ItemRegistry,
    targets: &[BomTarget],
    preferred: &PreferredRecipe,
    pool: &IngredientPool,
    options: BomOptions,
) -> BomSummary {
    let rules = BomRules::default();
    solve_targets_with_rules(book, items, targets, preferred, pool, options, &rules)
}

/// 带附加语义规则求解一组多目标需求。
pub fn solve_targets_with_rules(
    book: &FlowBook,
    items: &ItemRegistry,
    targets: &[BomTarget],
    preferred: &PreferredRecipe,
    pool: &IngredientPool,
    options: BomOptions,
    rules: &BomRules,
) -> BomSummary {
    let mut ctx = Solver {
        book,
        items,
        preferred,
        options,
        rules,
        guard: CycleGuard::new(),
        held_pool: pool.snapshot_totals(),
        out: RollupInput::new(pool),
    };
    for t in targets {
        if t.count == 0 || t.item_key.trim().is_empty() {
            continue;
        }
        if !ctx.out.roots.iter().any(|k| k == &t.item_key) {
            ctx.out.roots.push(t.item_key.clone());
        }
        ctx.expand(&t.item_key, t.count, true, t.recipe_id.as_deref());
    }
    finalize(ctx.out)
}

struct Solver<'a> {
    book: &'a FlowBook,
    items: &'a ItemRegistry,
    preferred: &'a PreferredRecipe,
    options: BomOptions,
    rules: &'a BomRules,
    guard: CycleGuard,
    held_pool: BTreeMap<String, u64>,
    out: RollupInput<'a>,
}

impl Solver<'_> {
    fn expand(&mut self, key: &str, need: u64, is_root: bool, target_rid: Option<&str>) {
        if need == 0 {
            return;
        }
        let res_id = self.book.id_by_key(key);
        let mut rem = need;
        let left = take_from(&mut self.out.leftover_pool, key, &mut rem);
        if let Err(c) = self.guard.enter(key.to_owned()) {
            self.leaf(key, res_id, need, left, rem, Some(c), false, false);
            return;
        }
        let choice = res_id.map_or(Choice::Raw, |id| {
            choose_way(
                self.book,
                self.preferred,
                &self.guard,
                self.options,
                id,
                key,
                target_rid,
            )
        });
        match choice {
            Choice::Use(w) => {
                let held = if !is_root && self.options.reuse_held_intermediates {
                    let take = take_from(&mut self.held_pool, key, &mut rem);
                    add_count(&mut self.out.held_consumed, key, take);
                    take
                } else {
                    0
                };
                self.expand_way(key, res_id.unwrap(), w, need, held, left, rem);
            }
            Choice::Raw => self.leaf(key, res_id, need, left, rem, None, false, false),
            Choice::CycleBroken(c) => {
                self.leaf(key, res_id, need, left, rem, Some(c), false, false)
            }
            Choice::Unresolved { depth_limited } => {
                self.leaf(key, res_id, need, left, rem, None, true, depth_limited);
            }
        }
        self.guard.leave();
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_way(
        &mut self,
        key: &str,
        id: usize,
        w: usize,
        need: u64,
        held: u64,
        left: u64,
        rem: u64,
    ) {
        let way = self.book.ways(id)[w].clone();
        let meta = self.book.way_meta(id, w).clone();
        let runs = rem.div_ceil(way.out.max(1));
        let produced = runs.saturating_mul(way.out.max(1));
        add_count(
            &mut self.out.leftover_pool,
            key,
            produced.saturating_sub(rem),
        );
        let node = self
            .out
            .nodes
            .entry(key.to_owned())
            .or_insert_with(|| BomNode::blank(key, Some(id)));
        if node.way_index.is_none() {
            node.way_index = Some(w);
            node.recipe_id = way.recipe_id.clone();
            node.station = Some(way.station.clone());
            node.process_kind = ProcessKind::from_station(Some(&way.station));
        }
        node.need = node.need.saturating_add(need);
        node.reused_held = node.reused_held.saturating_add(held);
        node.reused_leftover = node.reused_leftover.saturating_add(left);
        node.runs = node.runs.saturating_add(runs);
        node.produced = node.produced.saturating_add(produced);
        if runs == 0 {
            return;
        }
        self.out.stations.insert(way.station.clone());
        self.out.total_time_ms = self
            .out
            .total_time_ms
            .saturating_add(runs * u64::from(meta.time_ms));
        self.out.total_energy = self
            .out
            .total_energy
            .saturating_add(runs * u64::from(meta.energy));
        for &(bp_res, bp_cnt) in &meta.byproducts {
            add_count(
                &mut self.out.leftover_pool,
                self.book.res_key(bp_res),
                runs * bp_cnt,
            );
        }
        if let Some(rid) = way.recipe_id.as_deref() {
            self.rules.apply_recipe(
                rid,
                runs,
                &mut self.out.catalysts,
                &mut self.out.remainders,
                &mut self.out.durability,
                &mut self.out.leftover_pool,
            );
        }
        for &(in_res, per_run) in &way.inputs {
            let in_key = self.book.res_key(in_res).to_owned();
            if self.rules.is_catalyst(way.recipe_id.as_deref(), &in_key) {
                self.out.catalysts.insert(in_key);
                continue;
            }
            if let Some(wear) =
                self.rules
                    .input_tool_wear(self.items, way.recipe_id.as_deref(), &in_key, per_run)
            {
                add_count(&mut self.out.durability, &in_key, runs * wear);
                continue;
            }
            if let Some(ret) = self.rules.container_remainders.get(&in_key) {
                add_count(&mut self.out.remainders, ret, runs * per_run);
            }
            self.out
                .deps
                .entry(key.to_owned())
                .or_default()
                .insert(in_key.clone());
            self.expand(&in_key, runs.saturating_mul(per_run), false, None);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn leaf(
        &mut self,
        key: &str,
        id: Option<usize>,
        need: u64,
        left: u64,
        rem: u64,
        cyc: Option<Vec<String>>,
        unres: bool,
        dlim: bool,
    ) {
        let node = self
            .out
            .nodes
            .entry(key.to_owned())
            .or_insert_with(|| BomNode::blank(key, id));
        node.need = node.need.saturating_add(need);
        node.reused_leftover = node.reused_leftover.saturating_add(left);
        if let Some(c) = cyc {
            node.cycle_broken = true;
            for k in c {
                if !node.cycle_keys.contains(&k) {
                    node.cycle_keys.push(k);
                }
            }
        }
        node.unresolved |= unres;
        node.depth_limited |= dlim;
        add_count(&mut self.out.raw_need, key, rem);
    }
}

fn take_from(pool: &mut BTreeMap<String, u64>, key: &str, rem: &mut u64) -> u64 {
    let Some(avail) = pool.get_mut(key) else {
        return 0;
    };
    let take = (*avail).min(*rem);
    *avail -= take;
    *rem -= take;
    take
}
