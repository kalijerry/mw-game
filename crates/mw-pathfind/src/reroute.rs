//! 按最短耗时重选接收端点的辅助函数。

use crate::{search, Cell, Graph};
/// 查找从 `from` 出发、可容纳 `packet` 且满足 `accepts` 的最短耗时目标及其路径。
pub fn nearest_accepting(
    g: &dyn Graph,
    from: Cell,
    packet: u32,
    accepts: &dyn Fn(Cell) -> bool,
) -> Option<(Cell, Vec<Cell>)> {
    let tree = search(g, from, packet);
    let to = tree
        .reached()
        .filter(|&c| accepts(c))
        .min_by_key(|&c| (tree.time(c), c))?;
    Some((to, tree.path(to)?))
}
