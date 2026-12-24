//! 两格长的床的单机直写路径：放下、拆掉另一半、按世界事件收拾落单的半张。
//! 哪两格成对只由 [`mw_sandbox::bed`] 回答；走动作的路径在地形域里。

use mw_sandbox::bed::{half, Half};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, AIR};

fn half_of(reg: &dyn BlockRegistry, id: BlockId) -> Option<Half> {
    half(&reg.def(id)?.name)
}

/// `id` 是不是床的任意一半。
pub(crate) fn is_bed(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    half_of(reg, id).is_some()
}

/// 拆掉 `at` 上的床（`broken` 是被拆的方块）时清掉另一半，不另外掉东西。
pub(crate) fn break_partner(
    world: &mut World,
    reg: &dyn BlockRegistry,
    at: BlockPos,
    broken: BlockId,
) -> bool {
    let Some(found) = half_of(reg, broken) else {
        return false;
    };
    let partner = at.offset(found.offset);
    let other = reg.lookup(&found.other);
    if other.is_none() || world.block(partner) != other {
        return false;
    }
    world.set_block_with(partner, AIR, reg);
    true
}

/// 爆炸、命令等直接改掉了半张床时，把剩下的一半清掉。
pub(crate) fn mend(world: &mut World, reg: &dyn BlockRegistry, events: &[WorldEvent]) {
    for event in events {
        let WorldEvent::BlockChanged { pos, old, new } = *event else {
            continue;
        };
        if old != new && world.block(pos) == Some(new) {
            break_partner(world, reg, pos, old);
        }
    }
}
