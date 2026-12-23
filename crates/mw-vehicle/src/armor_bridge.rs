//! 装甲断缝到载具水密破口与隔舱合并的桥接辅助。
use crate::cell::{Cell3, DIRS};
use crate::flood::Hold;
use crate::grid::step;
use crate::skin::center;
use mw_armor::state::ArmorState;
use mw_armor::topology::ArmorTopology;
use rapier3d::prelude::Vector;
use std::collections::{BTreeMap, BTreeSet};

const AXES: [Cell3; 3] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

/// 将已断开接缝桥接至既有舱室列表：
/// - 若断缝落在隔开两间非气囊舱室的水密隔舱壁上，则按并查集合并成统一宽舱以体现真实自由液面 `b³` 失稳；
/// - 若断缝邻接某个非气囊舱室，则将该舱标记为 `breached = true` 并在断缝中点注册进水孔口。
///
/// 返回是否对 `holds` 的拓扑或开口作出了修改。
pub(crate) fn apply_armor_breaches(
    holds: &mut Vec<Hold>,
    topo: &ArmorTopology,
    state: &ArmorState,
) -> bool {
    let mut severed = Vec::new();
    for &sid in state.severed_seams() {
        if let Some(edge) = topo.seam(sid) {
            severed.push((edge.cell_a, edge.cell_b));
        }
    }
    if severed.is_empty() || holds.is_empty() {
        return false;
    }
    let mut changed = merge_bridged_holds(holds, &severed);
    for h in holds
        .iter_mut()
        .filter(|h| !h.gas && !h.raw_cells.is_empty())
    {
        let room_set: BTreeSet<Cell3> = h.raw_cells.iter().copied().collect();
        for &(a, b) in &severed {
            let touches = [a, b]
                .into_iter()
                .any(|c| DIRS.iter().any(|&d| room_set.contains(&step(c, d))));
            if !touches {
                continue;
            }
            if !h.breached {
                h.breached = true;
                changed = true;
            }
            let mid = (center(a) + center(b)) * 0.5;
            if !h
                .openings
                .iter()
                .any(|&op| (op - mid).length_squared() < 1e-6)
            {
                h.openings.push(mid);
                changed = true;
            }
        }
    }
    changed
}

/// 若已断开接缝切穿单格厚度的内部水密隔舱壁，则将隔舱两侧的非气囊舱室合并为单一连通舱室。
fn merge_bridged_holds(holds: &mut Vec<Hold>, severed: &[(Cell3, Cell3)]) -> bool {
    let mut cell_to_hold: BTreeMap<Cell3, usize> = BTreeMap::new();
    for (idx, h) in holds.iter().enumerate() {
        if h.gas {
            continue;
        }
        for &c in &h.raw_cells {
            cell_to_hold.insert(c, idx);
        }
    }
    let n = holds.len();
    let mut parent: Vec<usize> = (0..n).collect();
    let find = |parent: &mut [usize], mut x: usize| -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    };
    let mut any_merge = false;
    for &(a, b) in severed {
        for c in [a, b] {
            for d in AXES {
                let neg = [-d[0], -d[1], -d[2]];
                if let (Some(&h1), Some(&h2)) = (
                    cell_to_hold.get(&step(c, d)),
                    cell_to_hold.get(&step(c, neg)),
                ) {
                    let (r1, r2) = (find(&mut parent, h1), find(&mut parent, h2));
                    if r1 != r2 {
                        let (lo, hi) = (r1.min(r2), r1.max(r2));
                        parent[hi] = lo;
                        any_merge = true;
                    }
                }
            }
        }
    }
    if !any_merge {
        return false;
    }

    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n {
        let root = find(&mut parent, i);
        groups.entry(root).or_default().push(i);
    }
    let old = std::mem::take(holds);
    let mut out = Vec::with_capacity(groups.len());
    for members in groups.into_values() {
        if members.len() == 1 {
            out.push(old[members[0]].clone());
            continue;
        }
        let mut raw_set = BTreeSet::new();
        let mut openings: Vec<Vector> = Vec::new();
        let (mut vol_sum, mut flood_vol) = (0.0f32, 0.0f32);
        for &m in &members {
            let h = &old[m];
            raw_set.extend(h.raw_cells.iter().copied());
            for &op in &h.openings {
                if !openings.iter().any(|&ex| (ex - op).length_squared() < 1e-6) {
                    openings.push(op);
                }
            }
            let v = h.volume();
            vol_sum += v;
            flood_vol += h.flood * v;
        }
        let raw_cells: Vec<Cell3> = raw_set.into_iter().collect();
        let cells: Vec<Vector> = raw_cells.iter().map(|&c| center(c)).collect();
        let avg = if cells.is_empty() {
            Vector::ZERO
        } else {
            cells.iter().copied().sum::<Vector>() / cells.len() as f32
        };
        out.push(Hold {
            openings,
            raw_cells,
            cells,
            gas: false,
            breached: true,
            flood: if vol_sum > 0.0 {
                (flood_vol / vol_sum).clamp(0.0, 1.0)
            } else {
                0.0
            },
            flood_center: avg,
            free_surface_i: (0.0, 0.0),
        });
    }
    *holds = out;
    true
}
