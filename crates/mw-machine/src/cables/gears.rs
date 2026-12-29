//! 齿轮传动网络接线：把传动轴、大小齿轮、转角齿轮和动力源/无电缆负载交给
//! [`mw_geartrain::solve`] 统一解算，只在拆装或重建网络时重算一次。
//!
//! 仅包含至少一个 `gear_*` 零件的传动串由此模块接管；不含 `gear_*` 的旧直传轴/齿轮箱
//! 与蒸汽机继续沿用 [`super::drive`] 的原有逻辑。出现任意停因（`Jam`/`Crowded`/
//! `TooFast`/`Overload`）时，整串动力源与负载均被剥离至独立节点且不放大出力。

mod api;
pub(super) use api::GearBlock;

use super::drive::{Drives, Part};
use crate::bodies::Bodies;
use mw_geartrain::{solve, Axis, Cell, Fault, Part as GearPart, Side, Solved, MAX_RPM, RPM_EPS};
use mw_world::{BlockPos, Face};
use std::collections::{BTreeMap, BTreeSet};

/// 齿轮动力源默认基准转速（转每分，与 `mw-geartrain` 验收用例一致）。
pub(crate) const BASE_RPM: f64 = 16.0;
/// 齿轮动力源每档容量基准（零级水车 512，一级水车 1024）。
pub(crate) const BASE_CAPACITY: f64 = 512.0;
/// 机器默认每转每分的负载系数（一级粉碎机 8.0）。
pub(crate) const LOAD_IMPACT: f64 = 8.0;

/// 一串正在正常运转的齿轮传动及其电网接线摘要。
#[derive(Clone, Debug)]
pub(crate) struct DrivenTrain {
    pub(crate) node: usize,
    /// `(动力源坐标, 负载容量)`。
    pub(crate) sources: Vec<(BlockPos, f64)>,
    pub(crate) demand: f64,
    /// 去重后的受驱机器主格数量。
    pub(crate) loads: usize,
}

/// 一次全量齿轮解算结果，包含同串多面异速驱载引发的 `Jam` 修正。
pub(super) struct GearSolve {
    solved: Solved,
    faults: Vec<Option<Fault>>,
    load_owner: BTreeMap<Cell, BlockPos>,
    home_cell: BTreeMap<BlockPos, Cell>,
    cell_to_train: BTreeMap<BlockPos, usize>,
    claimed_trains: BTreeSet<usize>,
    train_cells: Vec<Vec<(BlockPos, GearPart)>>,
}

/// `drive.rs` 轴编号（0=y，1=x，2=z）转 [`Axis`]。
fn axis_from_u8(axis: u8) -> Option<Axis> {
    match axis {
        0 => Some(Axis::Y),
        1 => Some(Axis::X),
        2 => Some(Axis::Z),
        _ => None,
    }
}

fn to_cell(pos: BlockPos) -> Cell {
    [pos.x, pos.y, pos.z]
}

fn to_pos(cell: Cell) -> BlockPos {
    BlockPos::new(cell[0], cell[1], cell[2])
}

fn step_cell(cell: Cell, side: Side) -> Cell {
    let mut next = cell;
    let i = side.axis.index();
    next[i] = if side.positive {
        next[i].wrapping_add(1)
    } else {
        next[i].wrapping_sub(1)
    };
    next
}

fn side_of_face(face: Face) -> Side {
    match face {
        Face::NegX => Side::new(Axis::X, false),
        Face::PosX => Side::new(Axis::X, true),
        Face::NegY => Side::new(Axis::Y, false),
        Face::PosY => Side::new(Axis::Y, true),
        Face::NegZ => Side::new(Axis::Z, false),
        Face::PosZ => Side::new(Axis::Z, true),
    }
}

/// 与 `mw-geartrain/src/solve.rs` 一致的出轴口符号系数。
fn out_factor(part: GearPart, side: Side) -> f64 {
    match part {
        GearPart::Corner(a, b) if side == a => a.sign(),
        GearPart::Corner(_, b) if side == b => -b.sign(),
        _ => 1.0,
    }
}

fn record_fault(slot: &mut Option<Fault>, fault: Fault) {
    if slot.is_none_or(|old| fault < old) {
        *slot = Some(fault);
    }
}

/// 检查同串多面或同机器多格被异速/反向驱动时的 `Jam`（补齐 `solve.rs` `!is_load` 豁免）。
fn mark_load_jams(
    parts: &BTreeMap<Cell, GearPart>,
    solved: &Solved,
    load_owner: &BTreeMap<Cell, BlockPos>,
    claimed: &BTreeSet<usize>,
    faults: &mut [Option<Fault>],
) {
    for &id in claimed {
        let mut expected_by_home: BTreeMap<BlockPos, f64> = BTreeMap::new();
        for &load_cell in &solved.trains[id].loads {
            let owner = load_owner
                .get(&load_cell)
                .copied()
                .unwrap_or_else(|| to_pos(load_cell));
            let cell_rpm = solved.cells[&load_cell].rpm;
            let expected = *expected_by_home.entry(owner).or_insert(cell_rpm);
            if (cell_rpm - expected).abs() > RPM_EPS {
                record_fault(&mut faults[id], Fault::Jam);
            }
            for side in Side::ALL {
                let to = step_cell(load_cell, side);
                let Some(&other) = parts.get(&to) else {
                    continue;
                };
                if matches!(other, GearPart::Load { .. } | GearPart::Source { .. }) {
                    continue;
                }
                let target_side = side.opposite();
                if !other.has_port(target_side) {
                    continue;
                }
                let Some(&seen) = solved.cells.get(&to) else {
                    continue;
                };
                if seen.train != id || !seen.rpm.is_finite() || seen.rpm.abs() > MAX_RPM + RPM_EPS {
                    continue;
                }
                let incoming = seen.rpm * out_factor(other, target_side);
                if (incoming - expected).abs() > RPM_EPS {
                    record_fault(&mut faults[id], Fault::Jam);
                }
            }
        }
    }
}

fn collect_parts(
    drives: &Drives,
    loose: &BTreeSet<BlockPos>,
    bodies: &Bodies,
) -> (BTreeMap<Cell, GearPart>, BTreeMap<Cell, BlockPos>) {
    let mut parts: BTreeMap<Cell, GearPart> = BTreeMap::new();
    for (&pos, &part) in &drives.at {
        match part {
            Part::Gear(gb) => {
                parts.insert(to_cell(pos), gb.into_part());
            }
            Part::Shaft(axis) => {
                if let Some(a) = axis_from_u8(axis) {
                    parts.insert(to_cell(pos), GearPart::Shaft(a));
                }
            }
            Part::Source if loose.contains(&pos) => {
                let (rpm, capacity) = drives
                    .source_specs
                    .get(&pos)
                    .copied()
                    .unwrap_or((BASE_RPM, BASE_CAPACITY));
                parts.insert(to_cell(pos), GearPart::Source { rpm, capacity });
            }
            Part::Source | Part::Engine | Part::Gearbox => {}
        }
    }
    let touches_shaft = |map: &BTreeMap<Cell, GearPart>, pos: BlockPos| {
        Face::ALL.into_iter().any(|f| {
            matches!(
                map.get(&to_cell(pos.neighbor(f))),
                Some(
                    GearPart::Shaft(_)
                        | GearPart::Small(_)
                        | GearPart::Large(_)
                        | GearPart::Corner(_, _)
                )
            )
        })
    };
    let mut load_owner = BTreeMap::new();
    let mut pending_loads = Vec::new();
    for &home in loose {
        if drives.feeds.contains(&home) || drives.stores.contains(&home) {
            continue;
        }
        let mut cells = vec![home];
        cells.extend(bodies.cells(home));
        cells.sort();
        cells.dedup();
        let impact = drives
            .load_impacts
            .get(&home)
            .copied()
            .unwrap_or(LOAD_IMPACT);
        let mut assigned = false;
        for pos in cells {
            let cell = to_cell(pos);
            if parts.contains_key(&cell) || !touches_shaft(&parts, pos) {
                continue;
            }
            let weight = if assigned { 0.0 } else { impact };
            pending_loads.push((cell, weight));
            load_owner.insert(cell, home);
            assigned = true;
        }
    }
    for (cell, impact) in pending_loads {
        parts.insert(cell, GearPart::Load { impact });
    }
    (parts, load_owner)
}

impl Drives {
    pub(super) fn solve_gears(
        &self,
        loose: &BTreeSet<BlockPos>,
        bodies: &Bodies,
    ) -> Option<GearSolve> {
        if !self.at.values().any(|p| matches!(p, Part::Gear(_))) {
            return None;
        }
        let (parts, load_owner) = collect_parts(self, loose, bodies);
        let solved = solve(&parts);
        let mut faults: Vec<Option<Fault>> = solved.trains.iter().map(|t| t.fault).collect();
        let mut claimed_trains = BTreeSet::new();
        for (&cell, &turning) in &solved.cells {
            if matches!(self.at.get(&to_pos(cell)), Some(Part::Gear(_))) {
                claimed_trains.insert(turning.train);
            }
        }
        mark_load_jams(&parts, &solved, &load_owner, &claimed_trains, &mut faults);
        let mut cell_to_train = BTreeMap::new();
        let mut home_cell = BTreeMap::new();
        let mut train_cells = vec![Vec::new(); solved.trains.len()];
        for (&cell, &turning) in &solved.cells {
            if !claimed_trains.contains(&turning.train) {
                continue;
            }
            let pos = to_pos(cell);
            cell_to_train.insert(pos, turning.train);
            if let Some(&part) = parts.get(&cell) {
                train_cells[turning.train].push((pos, part));
            }
            if let Some(&owner) = load_owner.get(&cell) {
                cell_to_train.insert(owner, turning.train);
                home_cell.entry(owner).or_insert(cell);
            }
        }
        Some(GearSolve {
            solved,
            faults,
            load_owner,
            home_cell,
            cell_to_train,
            claimed_trains,
            train_cells,
        })
    }
}
