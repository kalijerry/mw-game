//! 粗网格里的树干：一根一格粗的树干在粗格里永远是少数，按多数投票会消失，
//! 树冠就浮在空中。投成空气的粗格，如果里面有一整段树干、往上能接到树冠，仍按树干画。

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::BlockPos;
use crate::world::BlockAccess;

/// 远景里这个位置算什么方块。含水植物按水算，免得水面上缺一块。
pub(crate) fn seen_at(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    p: BlockPos,
) -> BlockId {
    let id = world.block(p).unwrap_or(AIR);
    registry.submerged_in(id).unwrap_or(id)
}

/// 往上最多找几格方块的树冠。
const REACH: i32 = 24;

/// 方块列里的一格是什么。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Trunk(BlockId),
    Crown,
}

fn part(registry: &dyn BlockRegistry, id: BlockId) -> Option<Part> {
    if id == AIR {
        return None;
    }
    if registry.def(id).is_some_and(|d| d.waving) {
        // 会摆动又挡得住格子的是树叶；十字花草不算树冠。
        return crate::cross_mesh::seen_far(registry, id).then_some(Part::Crown);
    }
    registry.is_opaque(id).then_some(Part::Trunk(id))
}

/// 粗格 `cell` 里有一根通到树冠的树干时返回树干方块。
///
/// 树干指粗格里上下贯通、只由同一种实心方块和树叶组成的一列，
/// 再沿这一列往上，在断开之前碰到树叶。石柱、栅栏这类上面没有树叶的不算。
pub(crate) fn under_crown(
    step: i32,
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    cell: [i32; 3],
) -> Option<BlockId> {
    let base = cell.map(|c| c * step);
    (0..step * step).find_map(|k| {
        let (x, z) = (base[0] + k % step, base[2] + k / step);
        let mut trunk = None;
        for y in base[1]..base[1] + step + REACH {
            match part(registry, seen_at(world, registry, BlockPos::new(x, y, z))) {
                Some(Part::Trunk(id)) if trunk.is_none_or(|t| t == id) => trunk = Some(id),
                Some(Part::Crown) => return trunk,
                _ => return None,
            }
        }
        None
    })
}
