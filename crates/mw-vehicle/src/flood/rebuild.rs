//! 格子变了之后重建舱室列表：没被改动碰到的舱室沿用上次的结果，只重算受影响的。
//!
//! 结果和从头重建逐项相同，见 `rebuild/tests.rs`。
use super::Hold;
use crate::cell::{Cell3, DIRS};
use crate::dense::Dense;
use crate::grid::{step, Grid};
use crate::seal::Room;
use crate::skin::center;
use rapier3d::prelude::Vector;
use std::collections::HashMap;
#[cfg(test)]
mod tests;

/// 不属于任何舱室。
const NONE: u32 = u32::MAX;

/// 根据新拓扑 `rooms` 与旧舱室列表 `old` 构建最新 `Hold` 列表，同时保留破损进水舱。
///
/// `changed` 是上次建 `old` 之后变过的格子；不知道时给 `None`，全部重算。
pub(crate) fn build_holds(
    rooms: Vec<Room>,
    grid: &Grid,
    dense: &Dense,
    mut old: Vec<Hold>,
    changed: Option<&[Cell3]>,
) -> Vec<Hold> {
    // 每一格现在归第几个舱。
    let mut label = vec![NONE; dense.len()];
    for (i, r) in rooms.iter().enumerate() {
        for &c in &r.cells {
            label[dense.slot(c)] = i as u32;
        }
    }
    let same = unchanged(&rooms, &old);
    // 紧挨着改动格子的舱室，开口要重新找。
    let mut dirty = vec![changed.is_none(); rooms.len()];
    for &c in changed.unwrap_or_default() {
        for n in DIRS.map(|d| step(c, d)) {
            if dense.inside(n) {
                if let Some(d) = dirty.get_mut(label[dense.slot(n)] as usize) {
                    *d = true;
                }
            }
        }
    }
    // 舱形变了才需要按重叠找旧舱的水。
    let owner = same.contains(&None).then(|| owners(&old, dense));
    let floods: Vec<f32> = rooms
        .iter()
        .zip(&same)
        .map(|(r, same)| match (same, &owner) {
            (Some(j), _) if old[*j].gas => 0.0,
            (Some(j), _) => old[*j].flood,
            (None, Some(owner)) => best_overlap_flood(&r.cells, dense, owner, &old),
            (None, None) => 0.0,
        })
        .collect();
    let mut kept = vec![false; old.len()];
    for &j in same.iter().flatten() {
        kept[j] = true;
    }
    let mut out = Vec::with_capacity(rooms.len());
    for (i, r) in rooms.into_iter().enumerate() {
        let (raw_cells, cells, openings) = match same[i] {
            Some(j) => {
                let o = &mut old[j];
                let openings = if dirty[i] {
                    collect_openings(&r.cells, i as u32, &label, dense)
                } else {
                    std::mem::take(&mut o.openings)
                };
                (r.cells, std::mem::take(&mut o.cells), openings)
            }
            None => {
                let openings = collect_openings(&r.cells, i as u32, &label, dense);
                let cells = r.cells.iter().map(|&c| center(c)).collect();
                (r.cells, cells, openings)
            }
        };
        out.push(hold(raw_cells, cells, openings, r.gas, false, floods[i]));
    }
    lost_holds(&mut out, grid, dense, &mut label, &old, &kept);
    out
}

fn hold(
    raw_cells: Vec<Cell3>,
    cells: Vec<Vector>,
    openings: Vec<Vector>,
    gas: bool,
    breached: bool,
    flood: f32,
) -> Hold {
    let flood_center = mean_pos(&cells);
    Hold {
        openings,
        raw_cells,
        cells,
        gas,
        breached,
        flood,
        flood_center,
        free_surface_i: (0.0, 0.0),
    }
}

/// 每个新舱室对应的、格子一模一样的旧舱。破损舱的开口里可能有装甲断缝，不沿用。
fn unchanged(rooms: &[Room], old: &[Hold]) -> Vec<Option<usize>> {
    let first: HashMap<Cell3, usize> = old
        .iter()
        .enumerate()
        .filter(|(_, h)| !h.breached)
        .filter_map(|(i, h)| Some((*h.raw_cells.first()?, i)))
        .collect();
    rooms
        .iter()
        .map(|r| {
            let j = *first.get(r.cells.first()?)?;
            (old[j].raw_cells == r.cells).then_some(j)
        })
        .collect()
}

/// 追踪因船壳破洞而不再被 `rooms_in` 识别为水密的旧舱室，以破损舱身份真实灌水。
fn lost_holds(
    out: &mut Vec<Hold>,
    grid: &Grid,
    dense: &Dense,
    label: &mut [u32],
    old: &[Hold],
    kept: &[bool],
) {
    let Some((lo, hi)) = grid.bounds() else {
        return;
    };
    let rest = old.iter().zip(kept).filter(|(h, kept)| !**kept && !h.gas);
    for (o, _) in rest {
        let lost: Vec<Cell3> = o
            .raw_cells
            .iter()
            .copied()
            .filter(|&c| {
                (0..3).all(|i| c[i] >= lo[i] && c[i] <= hi[i])
                    && label[dense.slot(c)] == NONE
                    && !dense.solid(dense.slot(c))
            })
            .collect();
        if lost.is_empty() || count_wall_faces(&lost, dense) < 3 {
            continue;
        }
        let id = out.len() as u32;
        for &c in &lost {
            label[dense.slot(c)] = id;
        }
        let openings = collect_openings(&lost, id, label, dense);
        let cells = lost.iter().map(|&c| center(c)).collect();
        out.push(hold(lost, cells, openings, false, true, o.flood));
    }
}

/// 旧水舱的每一格属于第几个舱。只建一次，免得新舱和旧舱两两比对。
fn owners(old: &[Hold], dense: &Dense) -> Vec<u32> {
    let mut owner = vec![NONE; dense.len()];
    for (i, h) in old.iter().enumerate().filter(|(_, h)| !h.gas) {
        for &c in h.raw_cells.iter().filter(|&&c| dense.inside(c)) {
            owner[dense.slot(c)] = i as u32;
        }
    }
    owner
}

/// 重叠格数最多的旧舱的进水比例，一样多时取靠前的。
fn best_overlap_flood(room: &[Cell3], dense: &Dense, owner: &[u32], old: &[Hold]) -> f32 {
    let mut shared = std::collections::BTreeMap::<u32, usize>::new();
    for &c in room {
        let i = owner[dense.slot(c)];
        if i != NONE {
            *shared.entry(i).or_default() += 1;
        }
    }
    let mut best = (0usize, 0.0f32);
    for (i, overlap) in shared {
        if overlap > best.0 {
            best = (overlap, old[i as usize].flood);
        }
    }
    best.1
}

fn collect_openings(cells: &[Cell3], id: u32, label: &[u32], dense: &Dense) -> Vec<Vector> {
    let mut openings = Vec::new();
    for &c in cells {
        for d in DIRS {
            let n = step(c, d);
            if dense.inside(n) {
                let j = dense.slot(n);
                if label[j] == id || dense.watertight(j) {
                    continue;
                }
            }
            openings.push((center(c) + center(n)) * 0.5);
        }
    }
    openings
}

fn count_wall_faces(cells: &[Cell3], dense: &Dense) -> usize {
    let near = cells.iter().flat_map(|&c| DIRS.map(|d| step(c, d)));
    near.filter(|&n| dense.inside(n) && dense.watertight(dense.slot(n)))
        .count()
}

pub(super) fn mean_pos(cells: &[Vector]) -> Vector {
    if cells.is_empty() {
        return Vector::ZERO;
    }
    let sum: Vector = cells.iter().copied().sum();
    sum / cells.len() as f32
}
