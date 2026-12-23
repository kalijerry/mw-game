//! 走远了换一片区域，靠近了并到同一片，才撞得上。
use super::{Body, Regions, HOME};
use crate::region::REACH;
use mw_motion::Pose;
use mw_vehicle::Memory;
use std::collections::BTreeMap;

/// 正中相距这么近的必须在同一片区域。最长的载具半条对角线不到 170 格。
const NEAR: f64 = 512.0;

/// 一辆和它的正中，世界坐标。
type Seat = (Body, [f64; 3]);

impl Regions {
    /// 走远的、靠近别的区域的，说出各自该去哪片。`all` 是每辆的正中，世界坐标。
    ///
    /// 都在 0 号区域里、都没走远时马上返回，近处玩不多花时间。
    pub fn moves(&mut self, all: &[(Body, [f64; 3])]) -> Vec<(Body, u32)> {
        let used = |id: &u32| *id == 0 || all.iter().any(|(b, _)| b.region == *id);
        self.all.retain(|id, _| used(id));
        let stays = |(b, at): &(Body, [f64; 3])| self.of(*b).is_some_and(|r| r.away(*at) < REACH);
        if self.all.len() == 1 && all.iter().all(stays) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for group in groups(all) {
            let first = group[0].0.region;
            // 连成一长串、哪片都装不下的不再来回换，由物理自己的上限兜底。
            let long = (0..3).any(|i| {
                let ends = group.iter().map(|(_, at)| at[i]);
                let (lo, hi) = (ends.clone().reduce(f64::min), ends.reduce(f64::max));
                lo.zip(hi).is_some_and(|(lo, hi)| hi - lo > HOME)
            });
            let together = group.iter().all(|(b, _)| b.region == first);
            let settled = group.iter().all(|m| {
                let r = self.of(m.0);
                r.is_some_and(|r| r.away(m.1) < if long { REACH * 4.0 } else { REACH })
            });
            if together && settled {
                continue;
            }
            let places: Vec<_> = group.iter().map(|(_, at)| *at).collect();
            let to = self
                .housing(&places)
                .unwrap_or_else(|| self.open(places[0]));
            let gone = group.iter().filter(|(b, _)| b.region != to);
            out.extend(gone.map(|(b, _)| (*b, to)));
        }
        out
    }

    /// 把 `b` 原样搬到另一片区域，`pose` 和 `memory` 是它此刻的样子。搬不过去时没有，它已经不在物理里。
    pub fn shift(
        &mut self,
        b: Body,
        to: u32,
        loose: bool,
        (pose, memory): (&Pose, &Memory),
    ) -> Option<Body> {
        let current = self.current(b);
        let grid = self.remove(b)?;
        let new = self.add_to(to, grid, pose, loose).ok()?;
        self.recall(new, memory);
        self.energize(new, current);
        Some(new)
    }
}

/// 相距不到 [`NEAR`] 的归成一组，隔着别的连得上也算。组里和组间的次序只看编号。
fn groups(all: &[Seat]) -> Vec<Vec<Seat>> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| all[*a].1[0].total_cmp(&all[*b].1[0]));
    let mut root: Vec<usize> = (0..all.len()).collect();
    fn top(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for (n, &i) in order.iter().enumerate() {
        for &j in &order[n + 1..] {
            let gap: [f64; 3] = std::array::from_fn(|k| all[j].1[k] - all[i].1[k]);
            if gap[0] > NEAR {
                break;
            }
            if gap.iter().map(|v| v * v).sum::<f64>() < NEAR * NEAR {
                let (a, b) = (top(&mut root, i), top(&mut root, j));
                root[a.max(b)] = a.min(b);
            }
        }
    }
    let mut out: BTreeMap<usize, Vec<_>> = BTreeMap::new();
    for (i, m) in all.iter().enumerate() {
        out.entry(top(&mut root, i)).or_default().push(*m);
    }
    out.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_vehicle::{Cell, Grid, Tune};

    fn put(r: &mut Regions, x: f64) -> Seat {
        let mut grid = Grid::new();
        grid.set([0; 3], Cell::block(100.0, 50.0));
        let at = [x, 50.0, 0.0];
        let pose = Pose { at, ..Pose::REST };
        (r.add(grid, &pose, false).unwrap(), at)
    }

    fn go(r: &mut Regions, all: &mut [Seat]) -> usize {
        let moves = r.moves(all);
        for (b, to) in &moves {
            let (pose, memory) = (r.pose(*b).unwrap(), r.memory(*b).unwrap());
            let new = r.shift(*b, *to, false, (&pose, &memory)).unwrap();
            let seat = all.iter_mut().find(|(o, _)| o == b).unwrap();
            assert_eq!(r.pose(new).unwrap().at, seat.1);
            seat.0 = new;
        }
        moves.len()
    }

    #[test]
    fn near_the_world_origin_nothing_ever_moves() {
        let mut r = Regions::new(0.1, Tune::default());
        let mut all = [put(&mut r, 5.0), put(&mut r, -20_000.0)];
        assert_eq!(go(&mut r, &mut all), 0);
        all[0].1[0] = REACH - 1.0;
        assert!(r.moves(&all).is_empty());
        assert_eq!(r.all.len(), 1);
    }

    #[test]
    fn far_ones_get_their_own_region_and_empty_ones_go() {
        let mut r = Regions::new(0.1, Tune::default());
        let mut all = vec![put(&mut r, 5.0), put(&mut r, 2.0e9), put(&mut r, -2.0e9)];
        assert_eq!(r.all.len(), 3);
        assert_eq!(go(&mut r, &mut all), 0);
        let (b, _) = all.pop().unwrap();
        r.remove(b);
        go(&mut r, &mut all);
        assert_eq!(r.all.len(), 2);
    }

    #[test]
    fn two_that_meet_share_a_region() {
        let mut r = Regions::new(0.1, Tune::default());
        // 一辆从近处来，一辆从远处来，各在一片。
        let near = put(&mut r, HOME - 1.0);
        let far = put(&mut r, HOME + 1000.0);
        assert_ne!(near.0.region, far.0.region);
        let mut all = [near, far];
        assert_eq!(go(&mut r, &mut all), 0);
        let pose = Pose {
            at: [HOME + 400.0, 50.0, 0.0],
            ..Pose::REST
        };
        r.all
            .get_mut(&far.0.region)
            .unwrap()
            .set_pose(far.0.craft, &pose)
            .unwrap();
        all[1].1 = pose.at;
        assert_eq!(go(&mut r, &mut all), 1);
        assert_eq!(all[0].0.region, all[1].0.region);
        assert_eq!(go(&mut r, &mut all), 0, "并好以后不再来回换");
    }

    #[test]
    fn a_long_chain_does_not_keep_moving() {
        let mut r = Regions::new(0.1, Tune::default());
        let mut all: Vec<_> = (0..100)
            .map(|i| put(&mut r, 1e6 + f64::from(i) * 400.0))
            .collect();
        go(&mut r, &mut all);
        assert_eq!(go(&mut r, &mut all), 0);
    }
}
