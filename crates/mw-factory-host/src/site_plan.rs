//! 这一段开哪些电源端子、画哪些光束：发生器挨着谁、间距减半、经光束链送到哪里。

use crate::site_beam::{self, Hops};
use crate::site_generation::{Draw, Open, Plan, Row};
use mw_runtime::sites::power_link::{BEAM_AXES, CROWD_RADIUS};
use mw_world::spectacle::Spectacle;
use mw_world::{delta, BlockPos, Coord};
use std::collections::{BTreeMap, BTreeSet};

fn near(a: BlockPos, b: BlockPos) -> bool {
    let d = |a: Coord, b: Coord| delta(a, b).unsigned_abs() <= CROWD_RADIUS as u32;
    d(a.x, b.x) && d(a.y, b.y) && d(a.z, b.z)
}

/// 同组且挨得近的各减半（至少留 1）。
fn crowded(rows: &[Row]) -> Vec<u64> {
    rows.iter()
        .map(|r| {
            let close = |o: &Row| o.pos != r.pos && o.crowd == r.crowd && near(o.pos, r.pos);
            if r.crowd.is_some() && rows.iter().any(close) {
                (r.max / 2).max(1)
            } else {
                r.max
            }
        })
        .collect()
}

/// 贴着线缆的直接开端子；其余贴着链头的经光束送到链末端。
pub(crate) fn plans(rows: &[Row], hops: &Hops, cabled: impl Fn(BlockPos) -> bool) -> Vec<Plan> {
    let maxes = crowded(rows);
    let paths = site_beam::paths(hops);
    let mut used = BTreeSet::new();
    let mut heads: BTreeMap<BlockPos, Vec<usize>> = BTreeMap::new();
    for path in &paths {
        let head = path.relays[0];
        if heads.contains_key(&head) {
            continue;
        }
        let beside: Vec<usize> = (0..rows.len())
            .filter(|&i| {
                let p = rows[i].pos;
                !cabled(p) && BEAM_AXES.iter().any(|&d| head.offset(d) == p) && used.insert(i)
            })
            .collect();
        heads.insert(head, beside);
    }
    let mut out: Vec<Plan> = rows
        .iter()
        .zip(&maxes)
        .enumerate()
        .filter(|(i, _)| !used.contains(i))
        .map(|(_, (r, &max))| Plan {
            pos: r.pos,
            max,
            offer: r.offer,
            from: vec![(r.target, r.pos, r.offer)],
            path: None,
        })
        .collect();
    for path in paths {
        let from = &heads[&path.relays[0]];
        let end = *path.relays.last().expect("路上至少有链头");
        let draws: Vec<Draw> = from
            .iter()
            .map(|&i| (rows[i].target, rows[i].pos, rows[i].offer / path.share))
            .collect();
        let sum: u64 = from.iter().map(|&i| maxes[i]).sum();
        let max = site_beam::rating(sum / path.share, &path, hops);
        if max == 0 || !cabled(end) {
            continue;
        }
        let offer = site_beam::forward(draws.iter().map(|d| d.2).sum(), &path, hops);
        out.push(Plan {
            pos: end,
            max,
            offer,
            from: draws,
            path: Some(path),
        });
    }
    out
}

/// 每段接通的光束各一道；有能量经过的亮，空着的暗。
pub(crate) fn spectacles(hops: &Hops, open: &[Open]) -> Vec<(BlockPos, Spectacle)> {
    let lit: BTreeSet<BlockPos> = open
        .iter()
        .filter(|o| o.offered > 0)
        .filter_map(|o| o.path.as_ref())
        .flat_map(|p| p.relays.iter().copied())
        .collect();
    hops.iter()
        .flat_map(|(&at, h)| {
            let on = lit.contains(&at);
            h.outputs
                .iter()
                .filter(move |&&o| hops.contains_key(&site_beam::target(at, o)))
                .map(move |&(axis, dist)| (at, Spectacle::beam(at, axis, dist, on)))
        })
        .collect()
}
