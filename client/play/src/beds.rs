//! 两格长的床的单机直写路径：放下、拆掉另一半、按世界事件收拾落单的半张。
//! 哪两格成对只由 [`mw_sandbox::bed`] 回答；走动作的路径在地形域里。

use mw_sandbox::bed::{half, Half};
use mw_world::{BlockId, BlockRegistry};

fn half_of(reg: &dyn BlockRegistry, id: BlockId) -> Option<Half> {
    half(&reg.def(id)?.name)
}

/// `id` 是不是床的任意一半。
pub(crate) fn is_bed(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    half_of(reg, id).is_some()
}
