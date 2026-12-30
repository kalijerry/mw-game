//! 按跳数与坐标排序的可达目的地枚举与版本化列表。

use crate::{graph::cost, Cell, Graph};
use std::collections::{HashSet, VecDeque};

/// 从起点出发可达的目标单元及其跳数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dest {
    /// 目标单元坐标。
    pub cell: Cell,
    /// 从起点到达该单元的最少跳数。
    pub hops: u32,
}
/// 阻止特定货物或全部货物通行的单元约束。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    /// 被阻断的单元坐标。
    pub cell: Cell,
    /// 受限货物编号；为 `None` 时阻断所有货物。
    pub item: Option<u32>,
}

/// 枚举从 `from` 出发、避开 `blocks` 后所有满足 `accepts` 的目的地，按跳数与坐标排序。
pub fn destinations(
    g: &dyn Graph,
    from: Cell,
    accepts: &dyn Fn(Cell) -> bool,
    blocks: &[Block],
    item: u32,
) -> Vec<Dest> {
    let mut seen: HashSet<Cell> = blocks
        .iter()
        .filter(|b| b.item.is_none_or(|id| id == item))
        .map(|b| b.cell)
        .collect();
    let mut result = Vec::new();
    if !seen.insert(from) || cost(g, from, 1).is_none() {
        return result;
    }
    let mut queue = VecDeque::from([(from, 0u32)]);
    let mut neighbors = Vec::new();
    while let Some((at, hops)) = queue.pop_front() {
        if accepts(at) {
            result.push(Dest { cell: at, hops })
        }
        let Some(next) = hops.checked_add(1) else {
            continue;
        };
        neighbors.clear();
        g.neighbors(at, &mut neighbors);
        for &c in &neighbors {
            if seen.insert(c) && cost(g, c, 1).is_some() {
                queue.push_back((c, next))
            }
        }
    }
    result.sort_unstable_by_key(|d| (d.hops, d.cell));
    result
}

/// 绑定图版本的可达目的地列表快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestList {
    version: u64,
    /// 按跳数和单元坐标升序排列的目的地列表。
    pub entries: Vec<Dest>,
}
impl DestList {
    /// Rebuild when the graph, endpoint orientation, or filter revision
    /// changes. Callers use a distinct list for each item.
    pub fn new(
        g: &dyn Graph,
        from: Cell,
        accepts: &dyn Fn(Cell) -> bool,
        blocks: &[Block],
        item: u32,
    ) -> Self {
        Self {
            version: g.version(),
            entries: destinations(g, from, accepts, blocks, item),
        }
    }
    /// 判断本列表相对于图版本 `version` 是否已过期。
    pub fn stale_after(&self, version: u64) -> bool {
        self.version != version
    }
}
