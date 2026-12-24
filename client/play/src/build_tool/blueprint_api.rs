//! 蓝图：把一个方框里的方块和机器设置记下来，在别处照着放一份。
//!
//! 只平移，不旋转。方块按注册名记录（朝向已含在变体名里），机器设置按格记成文字：
//! 锁定的配方是 `recipe:<编号>`，改过的各面进出是 `faces:<位图>`，管件设置是 `Industry::config_of` 的原文。
//! 放的部分在 `paste`。

use crate::game::VoxelGame;
use mw_gear::tools_blueprint_later::{Blueprint, Selection};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};

/// 一次最多框多少格（64×64×64）。
pub const MAX_BLUEPRINT_CELLS: u64 = 262_144;

pub(super) fn cell_count(a: BlockPos, b: BlockPos) -> u64 {
    Selection::from_markers([a.x, a.y, a.z], [b.x, b.y, b.z])
        .size()
        .iter()
        .map(|&n| u64::from(n))
        .product()
}

impl VoxelGame {
    /// 记下 `a`、`b` 两角围成的方框。超过 [`MAX_BLUEPRINT_CELLS`] 或框里什么都没有返回 `None`。
    pub fn blueprint_copy(&mut self, a: BlockPos, b: BlockPos) -> Option<Blueprint> {
        if cell_count(a, b) > MAX_BLUEPRINT_CELLS {
            return None;
        }
        let area = Selection::from_markers([a.x, a.y, a.z], [b.x, b.y, b.z]);
        let world = self.dim.streamer.world();
        let registry = &*self.registry;
        let bp = area.scan("", "", |[x, y, z]| {
            let id = world
                .block(BlockPos::new(x, y, z))
                .filter(|&id| id != AIR && !self.is_fill(id))?;
            Some((registry.def(id)?.name.clone(), 0))
        });
        if bp.palette.is_empty() {
            return None;
        }
        Some(bp)
    }
}
