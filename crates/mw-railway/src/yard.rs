//! 编组场：零担列车要在车站边上有几股并排的长直平道。

use std::collections::{BTreeMap, BTreeSet};

use crate::track::Track;
use crate::Pos;

/// 编组场要几股道。
pub(crate) const YARD_TRACKS: usize = 3;
/// 股道离车站最远多少格。
const YARD_REACH: i32 = 24;

/// 编组 `cars` 节车时每股道至少多长。
pub(crate) fn needed(cars: usize) -> usize {
    (2 * (cars + 1)).max(8)
}

/// `station` 附近有几股长度够的并排直道（同一高度、同一方向里取最多的一组）。
pub(crate) fn tracks(track: &Track, station: Pos, length: usize) -> usize {
    let near = |p: &Pos| {
        [0, 2]
            .into_iter()
            .all(|i| mw_coord::delta(p[i], station[i]).abs() <= YARD_REACH)
    };
    let cells: BTreeSet<Pos> = track.cells().map(|c| c.0).filter(near).collect();
    let mut best = 0;
    // 沿 x 和沿 z 各看一遍。
    for axis in [0, 2] {
        let across = 2 - axis;
        let mut lines: BTreeMap<(mw_coord::Coord, mw_coord::Coord), Vec<mw_coord::Coord>> =
            BTreeMap::new();
        for p in &cells {
            lines.entry((p[1], p[across])).or_default().push(p[axis]);
        }
        let mut per_level: BTreeMap<mw_coord::Coord, usize> = BTreeMap::new();
        for ((level, _), mut along) in lines {
            along.sort_unstable();
            let mut run = 0;
            let mut longest = 0;
            for (i, v) in along.iter().enumerate() {
                let joined = i > 0 && mw_coord::delta(*v, along[i - 1]) == 1;
                run = if joined { run + 1 } else { 1 };
                longest = longest.max(run);
            }
            if longest >= length {
                *per_level.entry(level).or_default() += 1;
            }
        }
        best = best.max(per_level.values().copied().max().unwrap_or(0));
    }
    best
}
