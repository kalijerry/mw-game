//! 门外落脚点的曼哈顿距离。按实际目标构造平衡空间索引。

use mw_world::Coord;

type Point = [Coord; 2];

pub(super) struct GoalDistances(Vec<Point>);

impl GoalDistances {
    pub(super) fn new(points: impl Iterator<Item = Point>) -> Self {
        let mut points: Vec<_> = points.collect();
        points.sort_unstable();
        points.dedup();
        partition(&mut points, 0);
        Self(points)
    }

    pub(super) fn estimate(&self, at: Point) -> u64 {
        nearest(&self.0, at, 0, u64::MAX) * 10
    }
}

fn partition(points: &mut [Point], axis: usize) {
    if points.len() > 1 {
        let mid = points.len() / 2;
        let (left, _, right) = points.select_nth_unstable_by_key(mid, |p| p[axis]);
        partition(left, 1 - axis);
        partition(right, 1 - axis);
    }
}

fn nearest(points: &[Point], at: Point, axis: usize, best: u64) -> u64 {
    let (left, rest) = points.split_at(points.len() / 2);
    let Some((point, right)) = rest.split_first() else {
        return best;
    };
    let dx = point[0].abs_diff(at[0]);
    let dz = point[1].abs_diff(at[1]);
    let best = best.min(dx + dz);
    if best == 0 {
        return 0;
    }
    let (near, far) = if at[axis] <= point[axis] {
        (left, right)
    } else {
        (right, left)
    };
    let best = nearest(near, at, 1 - axis, best);
    if at[axis].abs_diff(point[axis]) < best {
        nearest(far, at, 1 - axis, best)
    } else {
        best
    }
}
