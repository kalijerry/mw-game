//! 六向发射器与投掷器的权威接线：在电路上升沿确定性选取非空槽位，
//! 并经交接日志原子提交容器、掉落与地形改动。

mod dispenser;

use crate::authority::block_table::reference;
use crate::authority::death_scatter::{table_index, DROP_CAP};
use crate::authority::exec_throw::spawn_line;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers::EMITTER;
use anyhow::Result;
use mw_coord::{coord, Coord};
use mw_journal::Handoff;
use mw_mod_containers::dispenser::{
    dropper_push_stage, facing_offset, is_dispenser, is_emitter, slot_counts, take_one_stage,
};
use mw_mod_containers::hopper::port;
use mw_mod_containers::ContainersStage;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::action::{ResKey, Stage};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, BlockRegistry, ChunkPos, LocalPos, CHUNK_SIZE};

impl AuthorityState {
    /// 处理最近一次电路推进中出现的发射器与投掷器上升沿事件。
    pub(in crate::authority) fn step_emitters(&mut self) -> Result<()> {
        let mut rises = self.circuit.rises();
        if rises.is_empty() {
            return Ok(());
        }
        rises.sort_unstable();
        for (at, pos) in rises {
            let Some(name) = self.emitter_block_name(pos) else {
                continue;
            };
            if !is_emitter(&name) || self.chests.containers.get(pos).is_none() {
                continue;
            }
            let Some(dir) = facing_offset(&name) else {
                continue;
            };
            let (Some(fx), Some(fy), Some(fz)) = (
                pos[0].checked_add(coord(dir[0])),
                pos[1].checked_add(coord(dir[1])),
                pos[2].checked_add(coord(dir[2])),
            ) else {
                continue;
            };
            let front = [fx, fy, fz];
            let counts = {
                let Some(chest) = self.chests.containers.get(pos) else {
                    continue;
                };
                slot_counts(chest)
            };
            let Some(slot) = self.circuit.site().peek_emitter_slot(pos, &counts) else {
                continue;
            };
            let fired = if is_dispenser(&name) {
                self.fire_dispenser(at, pos, front, dir, slot)?
            } else {
                self.fire_dropper(at, pos, front, dir, slot)?
            };
            if fired && !counts.is_empty() {
                self.circuit
                    .site_mut()
                    .set_emitter_next_slot(pos, (slot + 1) % counts.len());
            }
        }
        Ok(())
    }

    /// 投掷器：正面是已加载容器则精确推入 1 件（满/锁则不扣），否则向开放格吐出 1 件掉落物。
    fn fire_dropper(
        &mut self,
        at: u64,
        pos: [Coord; 3],
        front: [Coord; 3],
        dir: [i32; 3],
        slot: usize,
    ) -> Result<bool> {
        let front_name = self.emitter_block_name(front);
        if let Some(kind) = front_name.as_deref().and_then(port) {
            if self.chests.containers.get(front).is_some() {
                let down = dir[1] < 0;
                let Some(stage) =
                    dropper_push_stage(&self.chests.containers, pos, front, slot, kind, down)
                else {
                    return Ok(false);
                };
                self.commit_emitter_chest(at, stage)?;
                return Ok(true);
            }
        }
        if !self.emitter_front_open(front) {
            return Ok(false);
        }
        let Some((taken, stage)) = take_one_stage(&self.chests.containers, pos, slot) else {
            return Ok(false);
        };
        let key = self
            .chests
            .containers
            .get(pos)
            .map(|c| c.key_of(&taken))
            .unwrap_or_else(|| {
                let name = self.chests.items().get(taken.item).key.clone();
                ResKey::plain(name)
            });
        self.commit_emitter_drop(at, front, dir, &key, taken.count, stage)
    }

    pub(super) fn emitter_block_name(&self, [x, y, z]: [Coord; 3]) -> Option<String> {
        let (_, snap) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
        let chunk = ChunkPos::new(
            x.div_euclid(coord(CHUNK_SIZE)),
            y.div_euclid(coord(CHUNK_SIZE)),
            z.div_euclid(coord(CHUNK_SIZE)),
        );
        let local = LocalPos::new(
            x.rem_euclid(coord(CHUNK_SIZE)) as u8,
            y.rem_euclid(coord(CHUNK_SIZE)) as u8,
            z.rem_euclid(coord(CHUNK_SIZE)) as u8,
        );
        let id = snap.chunks.get(&chunk)?.get(local);
        self.catalog.block_names.get(id.0 as usize).cloned()
    }

    pub(super) fn emitter_block_id(&self, name: &str) -> Option<BlockId> {
        self.catalog
            .block_names
            .iter()
            .position(|n| n == name)
            .map(|i| BlockId(i as u32))
    }

    pub(super) fn emitter_front_open(&self, front: [Coord; 3]) -> bool {
        let Some(name) = self.emitter_block_name(front) else {
            return false;
        };
        let Ok(blocks) = reference() else {
            return false;
        };
        blocks
            .lookup(&name)
            .and_then(|id| blocks.def(id))
            .is_some_and(|d| !d.solid)
    }

    pub(super) fn emitter_drop_ready(&self, key: &ResKey) -> Option<u32> {
        let piles = self
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map_or(DROP_CAP, |(_, s)| s.drop_count);
        if piles >= DROP_CAP {
            return None;
        }
        table_index(self, key)
    }

    pub(super) fn commit_emitter_chest(&mut self, at: u64, stage: ContainersStage) -> Result<()> {
        let Some(part) = self.chest_part(&stage) else {
            return Ok(());
        };
        let op = self.chests.rev() + 1;
        let who = (PlayerId(EMITTER), OpId(op), at, Digest(0));
        self.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
        self.chests.commit(stage, at);
        Ok(())
    }

    pub(super) fn commit_emitter_drop(
        &mut self,
        at: u64,
        front: [Coord; 3],
        dir: [i32; 3],
        key: &ResKey,
        count: u32,
        stage: ContainersStage,
    ) -> Result<bool> {
        let Some(item_idx) = self.emitter_drop_ready(key) else {
            return Ok(false);
        };
        let Some(chest_part) = self.chest_part(&stage) else {
            return Ok(false);
        };
        let origin = front.map(|c| c as f64 + 0.5);
        let vel = [
            dir[0] as f64 * 2.0,
            dir[1] as f64 * 2.0 + 1.0,
            dir[2] as f64 * 2.0,
        ];
        let payload = spawn_line(self, None, (origin, vel), (item_idx, count, 500)).into_bytes();
        let expected_rev = self.world.revision(DROPS_ID).unwrap_or(0);
        let op = self.chests.rev() + 1;
        let who = (PlayerId(EMITTER), OpId(op), at, Digest(0));
        let drop_part = self.world_part(DROPS_ID, (EMITTER, op), &payload);
        let logged = self.log_parts(
            Ledger::Server,
            who,
            Handoff::None,
            vec![chest_part, drop_part],
            &[],
        )?;
        let sent = self.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: EMITTER,
            op,
            expected_revision: expected_rev,
            payload,
        });
        if let Err(err) = sent {
            self.void_logged(logged, who.0, who.1, at);
            anyhow::bail!("emitter drop failed: {err:?}");
        }
        if !Stage::is_empty(&stage) {
            self.chests.commit(stage, at);
        }
        Ok(true)
    }
}

impl super::CircuitHost {
    /// 未观察过任何地形且无在线玩家脚步记录时可跳过每拍电路扫描。
    pub(in crate::authority) fn is_dormant(&self) -> bool {
        self.seen.is_none() && self.prev_feet.is_empty()
    }
}
