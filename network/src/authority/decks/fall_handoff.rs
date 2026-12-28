//! 服务端附着空间重力方块结算：载具重算、`Broken` 空间掉落、`Exited` 与宿主移除交接外层刚体。

use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::ChunkEdits;
use crate::authority::writers;
use anyhow::Result;
use mw_coord::{coord, Coord};
use mw_runtime::action::ResKey;
use mw_space::Placed;
use mw_space_fall::{BrokenBlock, ExitedBody, StepOutcome};
use mw_space_store::SpaceKey;
use mw_world::BlockPos;
use std::collections::BTreeSet;

impl AuthorityState {
    /// 宿主空间即将拆除或停车时，撤出其名下全部未落定下落体并移交外层刚体。
    pub(in crate::authority) fn evacuate_space_fall(
        &mut self,
        key: SpaceKey,
        pre_placed: Option<Placed>,
    ) -> Result<()> {
        let exited = self.decks.fall.remove_space(key, pre_placed.as_ref());
        if exited.is_empty() {
            return Ok(());
        }
        self.handoff_exited_space_falls(exited)
    }

    pub(super) fn evacuate_missing_space_falls(&mut self) -> Result<()> {
        let gone: Vec<SpaceKey> = self
            .decks
            .fall
            .bodies()
            .map(|b| b.host)
            .filter(|&k| !self.decks.has_space(k))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        for key in gone {
            self.evacuate_space_fall(key, None)?;
        }
        Ok(())
    }

    pub(super) fn settle_space_fall_outcome(
        &mut self,
        key: SpaceKey,
        outcome: StepOutcome,
    ) -> Result<()> {
        if !self.decks.rings.contains_key(&key) {
            for &(host, at) in &outcome.removed_cells {
                if host == key {
                    self.reweigh_fall_cell(key, at)?;
                }
            }
            for settled in &outcome.settled {
                for &(at, _) in &settled.cells {
                    self.reweigh_fall_cell(key, at)?;
                }
            }
        }
        for broken in outcome.broken {
            self.spawn_broken_space_fall(broken)?;
        }
        if !outcome.exited.is_empty() {
            self.handoff_exited_space_falls(outcome.exited)?;
        }
        Ok(())
    }

    fn reweigh_fall_cell(&mut self, key: SpaceKey, at: BlockPos) -> Result<()> {
        let pre_poses = self.space_drop_poses();
        let out = {
            let Some((yard, spaces)) = self.decks.parts() else {
                return Ok(());
            };
            yard.fleet.edited(spaces, &yard.catalog, key, at)
        };
        if let Some(out) = out {
            let drops = self.gone_space_drops_payload(&out.gone, &pre_poses);
            self.settle_with_drops(None, &ChunkEdits::new(), &out, drops)?;
        }
        Ok(())
    }

    fn spawn_broken_space_fall(&mut self, broken: BrokenBlock) -> Result<()> {
        let Some(name) = self
            .catalog
            .block_names
            .get(broken.block.0 as usize)
            .cloned()
        else {
            return Ok(());
        };
        let Some(item_key) = mw_sandbox::mapping::drop_for_block(self.players.registry(), &name)
        else {
            return Ok(());
        };
        let Some(item) = table_index(self, &ResKey::plain(item_key)) else {
            return Ok(());
        };
        let cell = broken.at.map(|v| v.floor() as Coord);
        self.land_scatter_in(writers::FLEET, (broken.host.0, cell), (item, 1))?;
        Ok(())
    }

    fn handoff_exited_space_falls(&mut self, exited: Vec<ExitedBody>) -> Result<()> {
        let mut any_spawned = false;
        let ready_ok = self.dim.decks.ready(&self.catalog.block_names).is_ok();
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
            let spawned = if ready_ok {
                let decks = &mut self.decks;
                decks.yard.as_mut().is_some_and(|yard| {
                    match yard.fleet.spawn_loose(
                        &mut decks.spaces,
                        &yard.catalog,
                        &cells,
                        &body.pose,
                    ) {
                        Ok(key) => {
                            yard.loose_keys.insert(key);
                            true
                        }
                        Err(_) => false,
                    }
                })
            } else {
                false
            };
            if spawned {
                any_spawned = true;
            } else {
                // 车队配额满或不可搬运时安全退化为外层世界掉落物，确保不静默丢块。
                for c in &body.cells {
                    let Some(name) = self.catalog.block_names.get(c.block.0 as usize).cloned()
                    else {
                        continue;
                    };
                    let Some(item_key) =
                        mw_sandbox::mapping::drop_for_block(self.players.registry(), &name)
                    else {
                        continue;
                    };
                    let Some(item) = table_index(self, &ResKey::plain(item_key)) else {
                        continue;
                    };
                    let local = [
                        f64::from(c.offset[0]) + 0.5,
                        f64::from(c.offset[1]) + 0.5,
                        f64::from(c.offset[2]) + 0.5,
                    ];
                    let at = body.pose.point_out(local).map(|v| v.floor() as Coord);
                    self.land_spoil_as(writers::FLEET, at, (item, 1))?;
                }
            }
        }
        if any_spawned {
            self.commit_decks(None, &ChunkEdits::new(), Vec::new())?;
        }
        Ok(())
    }
}
