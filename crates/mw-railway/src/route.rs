//! 找路和线路条件：靠右优先的最短路、限制坡度、牵引定数。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::track::{heading, Track};
use crate::Pos;

/// 量坡度和弯道用的窗口长度，格。
const WINDOW: usize = 16;

/// 找路：从 `from` 到 `to`。`held` 是别的车占着的分区：在到达第一个空着的可停分区
/// （会让轨或 `to` 所在分区）之前不能进。`came` 是来向，除了在起点站之外不原地掉头。
pub(crate) fn find(
    track: &Track,
    from: Pos,
    to: Pos,
    came: Option<usize>,
    held: &BTreeSet<u32>,
) -> Option<Vec<Pos>> {
    type Node = (Pos, bool);
    let start: Node = (from, false);
    let mut back: BTreeMap<Node, Node> = BTreeMap::new();
    let mut queue = VecDeque::from([(start, came.unwrap_or(0))]);
    while let Some((node, way)) = queue.pop_front() {
        let (cell, clear) = node;
        if cell == to {
            let mut path = vec![cell];
            let mut at = node;
            while at != start {
                at = back[&at];
                path.push(at.0);
            }
            path.reverse();
            return Some(path);
        }
        // 右、直、左、后：两股平行线在两头相接时，对开的车各走各的右手边。
        for turn in [1, 0, 3, 2] {
            if turn == 2 && came.is_some() && cell == from {
                continue;
            }
            let dir = (way + turn) % 4;
            let Some(n) = track.next(cell, dir) else {
                continue;
            };
            let block = track.block(n);
            let mine = block == track.block(from);
            if !clear && !mine && block.is_some_and(|b| held.contains(&b)) {
                continue;
            }
            let safe = !mine && block.is_some_and(|b| track.has_siding(b) && !held.contains(&b));
            let next = (n, clear || safe);
            if next != start && !back.contains_key(&next) {
                back.insert(next, node);
                queue.push_back((next, dir));
            }
        }
    }
    None
}

/// 一条线路对牵引的限制。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoutePlan {
    /// 长度，格。
    pub length: u64,
    /// 限制坡道和弯道的合计阻力：任一段 16 格里“上坡格数×4＋转弯数”的最大值。
    pub ruling: u64,
    /// 全程架了接触网。
    pub wired: bool,
}

impl RoutePlan {
    pub(crate) fn of(track: &Track, path: &[Pos]) -> Self {
        let steps: Vec<u64> = (1..path.len())
            .map(|i| {
                let climb = mw_coord::delta(path[i][1], path[i - 1][1]) > 0;
                let turn =
                    i >= 2 && heading(path[i - 2], path[i - 1]) != heading(path[i - 1], path[i]);
                u64::from(climb) * 4 + u64::from(turn)
            })
            .collect();
        let mut sum = 0;
        let mut ruling = 0;
        for (i, step) in steps.iter().enumerate() {
            sum += step;
            if i >= WINDOW {
                sum -= steps[i - WINDOW];
            }
            ruling = ruling.max(sum);
        }
        let wired = |p: &Pos| track.get(*p).is_some_and(|r| r.wired || r.signal);
        Self {
            length: steps.len() as u64,
            ruling,
            wired: path.iter().all(wired),
        }
    }
}

/// 在限制阻力 `ruling` 下，平路牵引力 `pull` 还能拉多少（千分之一辆空车）。
pub fn capacity(pull: u64, ruling: u64) -> u64 {
    pull * 1000 * 16 / (16 + ruling)
}
