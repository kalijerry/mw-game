//! 附着空间重力方块结算：载具质量重算、`Broken` 转空间掉落物、`Exited` 与撤出移交 `Fleet::spawn_loose`。

use crate::game::VoxelGame;
use mw_space::Placed;
use mw_space_fall::ExitedBody;
use mw_space_store::SpaceKey;
use mw_world::{coord, BlockPos};

impl VoxelGame {
    /// 将越出空间边界或因宿主移除撤出的下落体移交外层 `Fleet::spawn_loose`（保留精确切向速度）。
    pub(in crate::spaces) fn handoff_exited_bodies(&mut self, exited: Vec<ExitedBody>) {
        for body in exited {
            let cells: Vec<_> = body
                .cells
                .iter()
                .map(|c| {
                    (
                        BlockPos::new(coord(c.offset[0]), coord(c.offset[1]), coord(c.offset[2])),
                        c.block,
                    )
                })
                .collect();
            if let Some(yard) = self.dim.spaces.yard.as_mut() {
                // 车队配额满或方块不可搬运时这一批不上车，掉落物已删除，不再退化为外层掉落。
                let _ = yard.fleet.spawn_loose(
                    &mut self.dim.spaces.spaces,
                    &yard.catalog,
                    &cells,
                    &body.pose,
                );
            }
        }
    }

    /// 撤出指定宿主空间名下全部未落定的空间下落体并交给外层刚体。
    pub(in crate::spaces) fn evacuate_space_fall(
        &mut self,
        key: SpaceKey,
        pre_placed: Option<Placed>,
    ) {
        let exited = self.dim.spaces.fall.remove_space(key, pre_placed.as_ref());
        if !exited.is_empty() {
            self.handoff_exited_bodies(exited);
        }
    }
}
