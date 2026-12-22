//! 粗网格里盖在水上的冰：一层冰底下压着好几格水，按多数投票会变回水面。
//! 从上面看到的是冰，所以投成液体的粗格，如果大半的列最上面是冰，就按冰画。

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::BlockPos;
use crate::world::BlockAccess;

/// 粗格 `cell` 里盖住至少一半列的那种透明整方块，没有就是 `None`。
pub(crate) fn over_liquid(
    step: i32,
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    cell: [i32; 3],
) -> Option<BlockId> {
    let base = cell.map(|c| c * step);
    let at = |x, y, z| world.block(BlockPos::new(x, y, z)).unwrap_or(AIR);
    let mut found: Option<BlockId> = None;
    let mut columns = 0;
    for k in 0..step * step {
        let (x, z) = (base[0] + k % step, base[2] + k / step);
        let mut down = (base[1]..base[1] + step).rev().map(|y| at(x, y, z));
        let Some(top) = down.find(|&id| registry.is_visible(id)) else {
            continue;
        };
        let lid = registry.is_translucent(top)
            && !registry.is_partial(top)
            && !registry.is_liquid(top)
            && down.next().is_some_and(|id| registry.is_liquid(id));
        if lid && found.is_none_or(|id| id == top) {
            found = Some(top);
            columns += 1;
        }
    }
    found.filter(|_| columns * 2 >= step * step)
}

/// 粗格里最高的 `id` 距格顶有几格：粗格顶面比真实表面高出的方块数。
pub(crate) fn top_drop(step: i32, world: &dyn BlockAccess, cell: [i32; 3], id: BlockId) -> u8 {
    let base = cell.map(|c| c * step);
    let holds = |y| {
        (0..step * step).any(|k| {
            let at = BlockPos::new(base[0] + k % step, base[1] + y, base[2] + k / step);
            world.block(at) == Some(id)
        })
    };
    (0..step)
        .position(|down| holds(step - 1 - down))
        .unwrap_or(0) as u8
}
