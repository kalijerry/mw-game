//! 附着空间重力方块结算：载具质量重算、`Broken` 转空间掉落物、`Exited` 与撤出移交 `Fleet::spawn_loose`。

use crate::game::VoxelGame;
use mw_items::ItemStack;
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_space::Placed;
use mw_space_fall::{BrokenBlock, ExitedBody, StepOutcome};
use mw_space_store::SpaceKey;
use mw_world::{coord, BlockPos};
use std::collections::BTreeSet;

impl VoxelGame {
    /// 结算单步 `mw-space-fall` 输出：同步载具外形/质量、碎块转空间掉落、越界转外层刚体。
    pub(super) fn settle_fall_outcome(
        &mut self,
        key: SpaceKey,
        outcome: StepOutcome,
        mut survival: Option<&mut crate::survival::Survival<'_>>,
    ) {
        if outcome.is_empty() {
            return;
        }
        let is_vehicle = self
            .dim
            .spaces
            .yard
            .as_ref()
            .is_some_and(|y| y.fleet.pose(key).is_some());
        if is_vehicle {
            let mut touched = BTreeSet::new();
            for &(k, p) in &outcome.removed_cells {
                if k == key {
                    touched.insert(p);
                }
            }
            for s in &outcome.settled {
                if s.host == key {
                    for &(p, _) in &s.cells {
                        touched.insert(p);
                    }
                }
            }
            for at in touched {
                self.reweigh_fall_cell(key, at, survival.as_deref_mut());
            }
        }
        for broken in outcome.broken {
            self.spawn_broken_space_block(broken);
        }
        self.handoff_exited_bodies(outcome.exited);
    }

    fn reweigh_fall_cell(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        survival: Option<&mut crate::survival::Survival<'_>>,
    ) {
        let pre_poses = self.space_drop_poses();
        let host = &mut self.dim.spaces;
        let Some(yard) = host.yard.as_mut().filter(|y| y.fleet.pose(key).is_some()) else {
            return;
        };
        host.works.touch(key);
        if let Some(out) = yard.fleet.edited(&mut host.spaces, &yard.catalog, key, at) {
            let gone = out.gone.clone();
            self.settle_outcome(out, survival);
            if !gone.is_empty() {
                self.evacuate_gone_drops(&gone, &pre_poses);
            }
        }
    }

    fn spawn_broken_space_block(&mut self, broken: BrokenBlock) {
        let Some(item) = self.bindings.drop_of(broken.block) else {
            return;
        };
        let max_stack = self.dim.simulation.state().base.items.max_stack(item);
        let loc = DropLocation::in_space(DEFAULT_DIM, broken.host.0);
        self.drop_item_in(
            loc,
            broken.at.map(|v| v as f32),
            ItemStack::new(item, 1),
            max_stack,
            0.4,
        );
    }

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
                    let world_at = body.pose.point_out(local).map(|v| v as f32);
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

    /// 清理所有宿主空间已消失的滞留空间下落体。
    pub(super) fn evacuate_missing_fall_bodies(&mut self) {
        let gone: Vec<SpaceKey> = self
            .dim
            .spaces
            .fall
            .sim
            .bodies()
            .map(|b| b.host)
            .filter(|&k| self.dim.spaces.spaces.get(k).is_none())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        for key in gone {
            self.evacuate_space_fall(key, None);
        }
    }
}
