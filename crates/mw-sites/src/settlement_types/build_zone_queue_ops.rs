//! 从 `settlement_types` 拆出：`build_zone_queue`、`span_axis`、`candidate_slots`。

use super::*;

pub(crate) fn build_zone_queue(
    seed: i64,
    site: &PlannedSite,
) -> Vec<(PlotZone, i64, i64, Option<Tag>)> {
    let h = hash3_versioned(1, seed, SETTLE_SALT, site.cell[0], 0, site.cell[1]);
    let home_count = 4 + below(h, 2) as usize;
    let mut q = vec![
        (PlotZone::Farmer, 7, 7, Some(Tag::FarmPlot)),
        (PlotZone::Mason, 6, 6, Some(Tag::Workshop)),
        (PlotZone::Smith, 6, 6, Some(Tag::Workshop)),
        (PlotZone::Peddler, 6, 5, Some(Tag::Workshop)),
        (PlotZone::CargoYard, 7, 7, Some(Tag::CargoYard)),
    ];
    for _ in 0..home_count {
        q.push((PlotZone::Home, 6, 6, Some(Tag::Home)));
    }
    q
}

pub(super) fn span_axis(base: i64, step: i64, side: i64, len: i64) -> (i64, i64) {
    let start = if step != 0 {
        base.min(base + step * (len - 1))
    } else if side > 0 {
        base
    } else {
        base - len + 1
    };
    (start, start + len - 1)
}

pub(crate) fn candidate_slots(
    anchor: [i64; 3],
    base_rot: Rot4,
    branches: &[Rot4],
    branch_len: i64,
    w: i64,
    d: i64,
) -> Vec<(PlotRect, Rot4)> {
    let (mut slots, ax, az) = (Vec::new(), anchor[0], anchor[2]);
    for &br in branches {
        let (dx, dz) = dir_vec(br);
        let (px, pz) = (-dz, dx);
        for &dist in &[5i64, 13, 21] {
            if dist + w.max(d) > branch_len + 8 {
                continue;
            }
            for side in [-1i64, 1] {
                let (cx, cz) = (
                    ax + dx * dist + px * side * 3,
                    az + dz * dist + pz * side * 3,
                );
                let (min_x, max_x) = span_axis(cx, dx, side, w);
                let (min_z, max_z) = span_axis(cz, dz, side, d);
                let rot = rotate_idx(br, if side > 0 { 1 } else { 3 });
                let r = PlotRect {
                    min_x,
                    min_z,
                    max_x,
                    max_z,
                };
                slots.push((r, rot));
            }
        }
    }
    for off in [
        (-28, -28),
        (21, -28),
        (-28, 21),
        (21, 21),
        (-19, -28),
        (12, -28),
        (-19, 21),
        (12, 21),
        (-28, -19),
        (21, -19),
        (-28, 12),
        (21, 12),
    ] {
        slots.push((
            PlotRect {
                min_x: ax + off.0,
                min_z: az + off.1,
                max_x: ax + off.0 + w - 1,
                max_z: az + off.1 + d - 1,
            },
            base_rot,
        ));
    }
    slots
}
