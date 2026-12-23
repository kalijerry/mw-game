//! 多工艺 BOM 子树切分：将工艺树划分为本地工作台可连锁步骤、可自动派单子树与缺失项。
//!
//! 本模块为纯确定性规则，不依赖存储网络实现包；已登记工艺蓝图的产物键集合
//! 与实时库存均以纯字符串集合传入，保证零反向依赖。

use std::collections::{BTreeMap, BTreeSet};

pub use super::dispatch_types::{
    BomDispatchPlan, DispatchBadge, LocalTableStep, ManualOrMissing, ManualReason,
    OrderDispatchTarget,
};
use super::{BomNode, BomSummary, ProcessKind};
use crate::flow::FlowBook;

/// 派单前按最新现货快照幂等扣减已有存货，剔除已满足的目标，避免重复下单。
pub fn deduct_live_stock(
    targets: &[(String, u64)],
    live_stock: &BTreeMap<String, u64>,
) -> Vec<(String, u64)> {
    let mut avail = live_stock.clone();
    targets
        .iter()
        .filter_map(|(key, qty)| {
            let take = avail.get_mut(key).map_or(0, |have| {
                let u = (*have).min(*qty);
                *have -= u;
                u
            });
            let net = qty.saturating_sub(take);
            (net > 0).then(|| (key.clone(), net))
        })
        .collect()
}

fn way_out_qty(node: &BomNode, book: Option<&FlowBook>) -> u64 {
    book.and_then(|b| b.ways(node.res_id?).get(node.way_index?))
        .map(|w| w.out.max(1))
        .unwrap_or_else(|| (node.produced / node.runs.max(1)).max(1))
}

fn absorb_children(
    node: &BomNode,
    elim_runs: u64,
    order_runs: u64,
    book: Option<&FlowBook>,
    patterns: &BTreeSet<String>,
    gross_abs: &mut BTreeMap<String, u64>,
    held_pool: &mut BTreeMap<String, u64>,
) -> Vec<String> {
    let mut covered = Vec::new();
    let Some(b) = book else { return covered };
    let (Some(rid), Some(w)) = (node.res_id, node.way_index) else {
        return covered;
    };
    let Some(way) = b.ways(rid).get(w) else {
        return covered;
    };
    for &(in_res, per_run) in &way.inputs {
        let child = b.res_key(in_res);
        let is_pat = patterns.contains(child);
        let abs_runs = elim_runs + if is_pat { order_runs } else { 0 };
        if abs_runs > 0 {
            *gross_abs.entry(child.to_owned()).or_insert(0) += abs_runs.saturating_mul(per_run);
        }
        if is_pat && order_runs > 0 {
            if let Some(ch_held) = held_pool.get_mut(child) {
                *ch_held = ch_held.saturating_sub(order_runs.saturating_mul(per_run));
            }
            if !covered.iter().any(|c| c == child) {
                covered.push(child.to_owned());
            }
        }
    }
    covered
}

/// 将 [`BomSummary`] 结合已登记工艺蓝图集合与实时库存，切分为本地步骤、自动工单与缺失项。
pub fn partition_bom(
    summary: &BomSummary,
    book: Option<&FlowBook>,
    pattern_outputs: &BTreeSet<String>,
    live_stock: &BTreeMap<String, u64>,
) -> BomDispatchPlan {
    let mut held_pool: BTreeMap<String, u64> = summary
        .nodes
        .iter()
        .map(|n| {
            let live = live_stock.get(&n.item_key).copied().unwrap_or(0);
            (n.item_key.clone(), n.reused_held.max(live))
        })
        .collect();
    let mut gross_abs: BTreeMap<String, u64> = BTreeMap::new();
    let (mut local_rev, mut orders_rev, mut manual) = (Vec::new(), Vec::new(), Vec::new());

    for node in summary.nodes.iter().rev() {
        if node.cycle_broken || node.unresolved {
            let reason = if node.cycle_broken {
                ManualReason::CycleBroken
            } else {
                ManualReason::Unresolved
            };
            manual.push(ManualOrMissing {
                item_key: node.item_key.clone(),
                need: node.need,
                reason,
                station: node.station.clone(),
                process_kind: node.process_kind,
            });
            continue;
        }
        if node.runs == 0 || node.way_index.is_none() {
            continue;
        }
        let abs = gross_abs.get(&node.item_key).copied().unwrap_or(0);
        let rem_gross = node
            .need
            .saturating_sub(node.reused_leftover)
            .saturating_sub(abs);
        if rem_gross == 0 {
            continue;
        }
        let out = way_out_qty(node, book);
        match node.process_kind {
            ProcessKind::Smelter | ProcessKind::Machine | ProcessKind::VaultPattern => {
                let held = held_pool.entry(node.item_key.clone()).or_insert(0);
                let use_held = (*held).min(rem_gross);
                *held -= use_held;
                let net_qty = rem_gross.saturating_sub(use_held);
                let solver_runs = rem_gross.saturating_sub(node.reused_held).div_ceil(out);
                let net_runs = net_qty.div_ceil(out);
                let elim_runs = solver_runs.saturating_sub(net_runs);
                let is_pat = pattern_outputs.contains(&node.item_key);
                let order_runs = if is_pat { net_runs } else { 0 };
                let covered = absorb_children(
                    node,
                    elim_runs,
                    order_runs,
                    book,
                    pattern_outputs,
                    &mut gross_abs,
                    &mut held_pool,
                );
                if net_qty == 0 {
                    continue;
                }
                if !is_pat {
                    manual.push(ManualOrMissing {
                        item_key: node.item_key.clone(),
                        need: net_qty,
                        reason: ManualReason::MissingPattern,
                        station: node.station.clone(),
                        process_kind: node.process_kind,
                    });
                    continue;
                }
                orders_rev.push(OrderDispatchTarget {
                    item_key: node.item_key.clone(),
                    qty: net_qty,
                    station: node.station.clone(),
                    process_kind: node.process_kind,
                    covered_descendants: covered,
                });
            }
            ProcessKind::Hand | ProcessKind::Workbench => {
                let Some(rid) = node.recipe_id.as_ref() else {
                    continue;
                };
                let net_need = rem_gross.saturating_sub(node.reused_held);
                if net_need == 0 {
                    continue;
                }
                let runs = net_need.div_ceil(out);
                local_rev.push(LocalTableStep {
                    item_key: node.item_key.clone(),
                    recipe_id: rid.clone(),
                    runs: u32::try_from(runs).unwrap_or(u32::MAX),
                    produced: runs.saturating_mul(out),
                    process_kind: node.process_kind,
                });
            }
            ProcessKind::RawGather => {}
        }
    }
    local_rev.reverse();
    orders_rev.reverse();
    manual.reverse();
    append_raw_deficits(
        summary,
        pattern_outputs,
        live_stock,
        &mut orders_rev,
        &mut manual,
    );
    BomDispatchPlan {
        local_table_steps: local_rev,
        order_targets: orders_rev,
        manual_or_missing: manual,
    }
}

fn append_raw_deficits(
    summary: &BomSummary,
    patterns: &BTreeSet<String>,
    live_stock: &BTreeMap<String, u64>,
    orders: &mut Vec<OrderDispatchTarget>,
    manual: &mut Vec<ManualOrMissing>,
) {
    for raw in &summary.raw_materials {
        if raw.deficit == 0 {
            continue;
        }
        if patterns.contains(&raw.item_key) && !orders.iter().any(|o| o.item_key == raw.item_key) {
            let live = live_stock.get(&raw.item_key).copied().unwrap_or(0);
            let qty = raw.deficit.saturating_sub(live.saturating_sub(raw.have));
            if qty > 0 {
                orders.push(OrderDispatchTarget {
                    item_key: raw.item_key.clone(),
                    qty,
                    station: None,
                    process_kind: ProcessKind::VaultPattern,
                    covered_descendants: Vec::new(),
                });
            }
        } else if !manual.iter().any(|m| m.item_key == raw.item_key) {
            manual.push(ManualOrMissing {
                item_key: raw.item_key.clone(),
                need: raw.deficit,
                reason: ManualReason::MissingMaterial,
                station: None,
                process_kind: ProcessKind::RawGather,
            });
        }
    }
}
