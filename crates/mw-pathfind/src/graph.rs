//! 寻路图快照抽象与通行代价判定。

use mw_coord::Coord;

/// 三维世界网格单元坐标。
pub type Cell = [Coord; 3];

/// 只读寻路图快照接口。
pub trait Graph {
    /// 将从 `c` 可直接前往的邻居单元追加到 `out`。
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>);
    /// 返回单元 `c` 的通行耗时（毫秒）；不可通行时返回 `None`。
    fn service_ms(&self, c: Cell) -> Option<u32>;
    /// 返回单元 `c` 可通过的最大载荷宽度，默认不限制。
    fn packet(&self, _c: Cell) -> u32 {
        u32::MAX
    }
    /// A promise that every edge joins two cells one step apart along one axis,
    /// and that every passable cell takes at least this long. It lets
    /// [`crate::route_astar`] stop at the goal. `None` promises nothing. A graph
    /// that breaks its promise gets wrong routes.
    fn local_min_ms(&self) -> Option<u32> {
        None
    }
    /// 返回图快照版本号；未提供变更列表时缓存据此判断是否全量失效。
    fn version(&self) -> u64 {
        0
    }
}

pub(crate) fn cost(g: &dyn Graph, c: Cell, packet: u32) -> Option<u64> {
    match g.service_ms(c) {
        Some(ms) if ms > 0 && g.packet(c) >= packet.max(1) => Some(ms.into()),
        _ => None,
    }
}
