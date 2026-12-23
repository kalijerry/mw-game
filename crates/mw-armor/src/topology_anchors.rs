//! 拓扑编译器内部子阶段：平行条带接缝生成、自动止裂锚点识别与有效跨距 `L_eff` 计算。
use crate::types::{
    AnchorId, AnchorKind, CellInput, CrossPlyAnchor, LocalCell, SeamEdge, SeamId, StripId,
    StripInfo,
};
use std::collections::{BTreeMap, BTreeSet};

/// 编译同平面、同主轴且横向相邻条带之间的单格级接缝边。
pub(crate) fn build_seams(
    cells: &BTreeMap<LocalCell, CellInput>,
    strips: &[StripInfo],
    cell_to_strip: &BTreeMap<LocalCell, StripId>,
) -> (Vec<SeamEdge>, BTreeMap<LocalCell, Vec<SeamId>>) {
    let mut pairs: BTreeSet<(LocalCell, LocalCell)> = BTreeSet::new();
    for (&cell, input) in cells {
        let dir = input.axis.transverse_offset(input.plate_normal);
        for sign in [-1, 1] {
            let nb = [
                cell[0] + dir[0] * sign,
                cell[1] + dir[1] * sign,
                cell[2] + dir[2] * sign,
            ];
            let Some(other) = cells.get(&nb) else {
                continue;
            };
            if other.plate_normal != input.plate_normal || other.axis != input.axis {
                continue;
            }
            if cell_to_strip[&cell] == cell_to_strip[&nb] {
                continue;
            }
            let pair = if cell < nb { (cell, nb) } else { (nb, cell) };
            pairs.insert(pair);
        }
    }

    let mut seams = Vec::with_capacity(pairs.len());
    let mut cell_to_seams: BTreeMap<LocalCell, Vec<SeamId>> = BTreeMap::new();
    for (idx, (cell_a, cell_b)) in pairs.into_iter().enumerate() {
        let id = SeamId(idx as u32);
        let strip_a = cell_to_strip[&cell_a];
        let strip_b = cell_to_strip[&cell_b];
        let sa = &strips[strip_a.0 as usize];
        let sb = &strips[strip_b.0 as usize];
        let edge = SeamEdge {
            id,
            strip_a: strip_a.min(strip_b),
            strip_b: strip_a.max(strip_b),
            cell_a,
            cell_b,
            axis: sa.axis,
            length: 1.0,
            thickness: 0.5 * (sa.thickness + sb.thickness),
            efficiency: sa
                .armor_def
                .seam_efficiency
                .min(sb.armor_def.seam_efficiency),
            is_arrested: false,
        };
        cell_to_seams.entry(cell_a).or_default().push(id);
        cell_to_seams.entry(cell_b).or_default().push(id);
        seams.push(edge);
    }
    (seams, cell_to_seams)
}

/// 扫描全部六向相邻接触面，自动生成正交叠层与相交板材止裂锚点并标记受拦截接缝。
pub(crate) fn build_anchors(
    cells: &BTreeMap<LocalCell, CellInput>,
    strips: &mut [StripInfo],
    seams: &mut [SeamEdge],
    cell_to_strip: &BTreeMap<LocalCell, StripId>,
) -> Vec<CrossPlyAnchor> {
    const DIRS: [[i32; 3]; 3] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
    let mut raw: Vec<(AnchorKind, LocalCell, LocalCell)> = Vec::new();
    for (&cell_a, a) in cells {
        for d in DIRS {
            let cell_b = [cell_a[0] + d[0], cell_a[1] + d[1], cell_a[2] + d[2]];
            let Some(b) = cells.get(&cell_b) else {
                continue;
            };
            let normal_dot = i16::from(a.plate_normal[0]) * i16::from(b.plate_normal[0])
                + i16::from(a.plate_normal[1]) * i16::from(b.plate_normal[1])
                + i16::from(a.plate_normal[2]) * i16::from(b.plate_normal[2]);
            let stacked_along_normal = (d[0] * i32::from(a.plate_normal[0])
                + d[1] * i32::from(a.plate_normal[1])
                + d[2] * i32::from(a.plate_normal[2]))
            .abs()
                == 1;
            let kind =
                if normal_dot.abs() == 1 && stacked_along_normal && a.axis.is_orthogonal_to(b.axis)
                {
                    AnchorKind::CrossPly
                } else if normal_dot == 0 {
                    AnchorKind::IntersectingPlate
                } else {
                    continue;
                };
            raw.push((kind, cell_a, cell_b));
        }
    }
    raw.sort();

    let mut anchored_cells: BTreeSet<LocalCell> = BTreeSet::new();
    let mut anchors = Vec::with_capacity(raw.len());
    for (idx, (kind, cell_a, cell_b)) in raw.into_iter().enumerate() {
        let id = AnchorId(idx as u32);
        let strip_a = cell_to_strip[&cell_a];
        let strip_b = cell_to_strip[&cell_b];
        let (sa, sb, ca, cb) = if strip_a <= strip_b {
            (strip_a, strip_b, cell_a, cell_b)
        } else {
            (strip_b, strip_a, cell_b, cell_a)
        };
        let axis_a = strips[sa.0 as usize].axis;
        let axis_b = strips[sb.0 as usize].axis;
        anchors.push(CrossPlyAnchor {
            id,
            kind,
            strip_a: sa,
            strip_b: sb,
            cell_a: ca,
            cell_b: cb,
            support_coord_a: ca[axis_a.index()],
            support_coord_b: cb[axis_b.index()],
        });
        strips[sa.0 as usize].anchor_ids.push(id);
        strips[sb.0 as usize].anchor_ids.push(id);
        anchored_cells.insert(ca);
        anchored_cells.insert(cb);
    }

    for strip in strips.iter_mut() {
        strip.anchor_ids.sort();
        strip.anchor_ids.dedup();
    }
    for seam in seams.iter_mut() {
        if anchored_cells.contains(&seam.cell_a) || anchored_cells.contains(&seam.cell_b) {
            seam.is_arrested = true;
        }
    }
    anchors
}

/// 根据每条条带关联的止裂锚点站位，计算最大无支撑有效屈曲跨距 `L_eff`。
pub(crate) fn update_effective_spans(strips: &mut [StripInfo], anchors: &[CrossPlyAnchor]) {
    for strip in strips.iter_mut() {
        let len = strip.cells.len() as f32;
        if strip.anchor_ids.is_empty() || strip.cells.len() <= 1 {
            strip.effective_span = len;
            continue;
        }
        let axis_idx = strip.axis.index();
        let origin = strip.cells[0][axis_idx] as f32;
        let mut stations = Vec::with_capacity(strip.anchor_ids.len() + 2);
        stations.push(0.0_f32);
        for &aid in &strip.anchor_ids {
            let anchor = &anchors[aid.0 as usize];
            let coord = if anchor.strip_a == strip.id {
                anchor.support_coord_a
            } else {
                anchor.support_coord_b
            };
            let pos = ((coord as f32 - origin) + 0.5).max(0.0).min(len);
            stations.push(pos);
        }
        stations.push(len);
        stations.sort_by(f32::total_cmp);

        let mut max_gap = 0.0_f32;
        for win in stations.windows(2) {
            let gap = win[1] - win[0];
            if gap > max_gap {
                max_gap = gap;
            }
        }
        strip.effective_span = max_gap.max(1.0).min(len);
    }
}
