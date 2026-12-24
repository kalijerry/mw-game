//! 附着空间重力方块结算：载具质量重算、`Broken` 转空间掉落物、`Exited` 与撤出移交 `Fleet::spawn_loose`。

use crate::game::VoxelGame;
use mw_items::ItemStack;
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
            let spawned = self.dim.spaces.yard.as_mut().is_some_and(|yard| {
                yard.fleet
                    .spawn_loose(
                        &mut self.dim.spaces.spaces,
                        &yard.catalog,
                        &cells,
                        &body.pose,
                    )
                    .is_ok()
            });
            if !spawned {
                // 车队配额满或方块不可搬运时退化为外层掉落物，确保不静默丢方块。
                for c in &body.cells {
                    let Some(item) = self.bindings.drop_of(c.block) else {
                        continue;
                    };
                    let max_stack = self.dim.simulation.state().base.items.max_stack(item);
                    let local = [
                        f64::from(c.offset[0]) + 0.5,
                        f64::from(c.offset[1]) + 0.5,
                        f64::from(c.offset[2]) + 0.5,
                    ];
                    let world_at = body.pose.point_out(local);
                    self.drop_item(world_at, ItemStack::new(item, 1), max_stack, 0.4);
                }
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
