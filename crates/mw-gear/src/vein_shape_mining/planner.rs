//! 矿脉/原木连锁挖掘与形状掘进规划函数。

use std::collections::{BTreeSet, VecDeque};

use crate::tool::ToolState;

use super::shapes::{add_scaled, shape_cells, Cell, Facing, ShapeMode};
use super::{Adjacency, CellInfo, MineConfig, MinePlan, MineResources, StopReason};

fn neighbor_offsets(adjacency: Adjacency) -> impl Iterator<Item = Cell> {
    const FACE6: [Cell; 6] = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    let iter_face = matches!(adjacency, Adjacency::Face6);
    (-1..=1)
        .flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| [x, y, z])))
        .filter(move |&o| o != [0, 0, 0] && (!iter_face || FACE6.contains(&o)))
}

fn can_afford_one(config: &MineConfig, rem_dur: u32, rem_sat: u32) -> Result<(), StopReason> {
    let needed = config
        .wear_per_block
        .saturating_add(config.min_durability_reserve);
    if rem_dur < needed {
        return Err(StopReason::LowDurability);
    }
    if rem_sat < config.satiety_per_block {
        return Err(StopReason::OutOfSatiety);
    }
    Ok(())
}

/// 规划矿脉/原木连锁挖掘：从起点做有上限的 BFS，仅收录同种可连锁方块。
pub fn plan_vein_mine<'a, F, P>(
    origin: Cell,
    config: &MineConfig,
    resources: MineResources,
    inspect: F,
    can_mine_at: P,
) -> MinePlan
where
    F: Fn(Cell) -> Option<CellInfo<'a>>,
    P: Fn(Cell) -> bool,
{
    let mut plan = MinePlan::empty();
    let Some(start) = inspect(origin) else {
        return plan;
    };
    if config.protect_special && start.kind.is_protected() {
        plan.skipped_protected = 1;
        plan.stop = StopReason::ProtectedBlock;
        return plan;
    }
    if !can_mine_at(origin) {
        plan.skipped_denied = 1;
        plan.stop = StopReason::ClaimDenied;
        return plan;
    }
    if start.hardness_level > config.tool_hardness {
        plan.skipped_hard = 1;
        plan.stop = StopReason::HardnessTooLow;
        return plan;
    }
    if !start.kind.is_vein_eligible() {
        plan.stop = StopReason::NotVeinEligible;
        return plan;
    }
    if config.max_blocks == 0 {
        plan.stop = StopReason::BlockLimit;
        return plan;
    }

    let (mut rem_dur, mut rem_sat) = (resources.remaining_durability, resources.satiety);
    let mut seen = BTreeSet::from([origin]);
    let mut queue = VecDeque::from([origin]);
    while let Some(pos) = queue.pop_front() {
        if plan.targets.len() >= config.max_blocks {
            plan.stop = StopReason::BlockLimit;
            break;
        }
        if let Err(reason) = can_afford_one(config, rem_dur, rem_sat) {
            plan.stop = reason;
            break;
        }
        plan.record_cell(pos, config, &mut rem_dur, &mut rem_sat);
        for off in neighbor_offsets(config.adjacency) {
            let Some(next) = add_scaled(pos, off, 1) else {
                continue;
            };
            if seen.contains(&next) {
                continue;
            }
            let Some(info) = inspect(next) else { continue };
            if config.protect_special && info.kind.is_protected() {
                seen.insert(next);
                plan.skipped_protected += 1;
                continue;
            }
            if info.id != start.id || info.kind != start.kind {
                continue;
            }
            seen.insert(next);
            if !can_mine_at(next) {
                plan.skipped_denied += 1;
            } else if info.hardness_level > config.tool_hardness {
                plan.skipped_hard += 1;
            } else {
                queue.push_back(next);
            }
        }
    }
    plan
}

/// 规划形状掘进：对形状模板内的每一格执行保护、领地、硬度与资源检查。
pub fn plan_shape_mine<'a, F, P>(
    origin: Cell,
    facing: Facing,
    mode: ShapeMode,
    config: &MineConfig,
    resources: MineResources,
    inspect: F,
    can_mine_at: P,
) -> MinePlan
where
    F: Fn(Cell) -> Option<CellInfo<'a>>,
    P: Fn(Cell) -> bool,
{
    let mut plan = MinePlan::empty();
    let (mut rem_dur, mut rem_sat) = (resources.remaining_durability, resources.satiety);
    for cell in shape_cells(origin, facing, mode) {
        if plan.targets.len() >= config.max_blocks {
            plan.stop = StopReason::BlockLimit;
            break;
        }
        let Some(info) = inspect(cell) else { continue };
        if config.protect_special && info.kind.is_protected() {
            plan.skipped_protected += 1;
        } else if !can_mine_at(cell) {
            plan.skipped_denied += 1;
        } else if info.hardness_level > config.tool_hardness {
            plan.skipped_hard += 1;
        } else if let Err(reason) = can_afford_one(config, rem_dur, rem_sat) {
            plan.stop = reason;
            break;
        } else {
            plan.record_cell(cell, config, &mut rem_dur, &mut rem_sat);
        }
    }
    plan
}

/// 将规划好的消耗结算到工具耐久与玩家饱食度上。
pub fn apply_mine_plan(
    tool: &mut ToolState,
    max_durability: u32,
    satiety: &mut u32,
    plan: &MinePlan,
) {
    if plan.wear_cost > 0 {
        tool.use_once(max_durability, plan.wear_cost);
    }
    *satiety = satiety.saturating_sub(plan.satiety_cost);
}
