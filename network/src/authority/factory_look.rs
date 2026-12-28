//! 设备外观写入：工厂线算出的“哪一格该换成哪个方块”由这里落进地形，并先写交接日志。
//!
//! 外观每刻按镜像重算，所以写不成（区块没驻留、日志失败）只记一行，下一刻自然重来；
//! 崩溃重放时工厂线不落地（见 `replay_factory_to`），重放结束后随现场运行补写。

use super::factory_step::FACTORY_WRITER;
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::TERRAIN_ID;
use mw_coord::coord;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};
use std::collections::BTreeSet;

mod build;

impl AuthorityState {
    /// 整机缺了一角就整台倒下（清掉剩下的格子，退一份整机）。挖掘会一次拆完所有格子，
    /// 这里接住指令、爆炸等只改到某几格的情况。
    pub(super) fn land_torn_machines(&mut self) {
        let Some(factory) = self.dim.factory.as_mut() else {
            return;
        };
        let table = &self.catalog.block_table;
        let (changes, torn) = factory.take_torn(|b| table.body(b));
        if torn.clear.is_empty() {
            return;
        }
        let edits = torn.clear.iter().map(|&p| (p, mw_world::AIR)).collect();
        let landed = self.land_block_edits(edits);
        let names = &self.catalog.block_names;
        if let Some(factory) = self.dim.factory.as_mut() {
            if landed {
                factory.refund_fallen(&torn.fallen, |b| names.get(b.0 as usize).cloned());
            } else {
                factory.put_back_changes(changes);
            }
        }
    }

    /// 把设备部件的新外观写进当前维度的地形：一刻一条多行放置命令，修订加一。
    pub(super) fn land_factory_looks(&mut self) {
        let Some(edits) = self.factory.as_mut().map(|f| f.take_looks()) else {
            return;
        };
        self.land_block_edits(edits);
    }

    /// 把一批“某格换成某方块”写进当前维度的地形，先写交接日志；写不成记一行并返回假，由调用方重来。
    /// 战斗的路障被打垮也走这里。
    pub(super) fn land_block_edits(&mut self, edits: Vec<(BlockPos, mw_world::BlockId)>) -> bool {
        let mut lines = Vec::new();
        let mut chunks = BTreeSet::new();
        for &(pos, id) in &edits {
            let Some(name) = self.catalog.block_names.get(id.0 as usize) else {
                continue;
            };
            lines.push(format!("place {} {} {} {name}", pos.x, pos.y, pos.z));
            chunks.insert(ChunkPos::new(
                pos.x.div_euclid(coord(CHUNK_SIZE)),
                pos.y.div_euclid(coord(CHUNK_SIZE)),
                pos.z.div_euclid(coord(CHUNK_SIZE)),
            ));
        }
        if lines.is_empty() {
            return true;
        }
        let payload = lines.join("\n").into_bytes();
        let Some(rev) = self.world.revision(TERRAIN_ID) else {
            return false;
        };
        let (op, now) = (rev + 1, self.world.now_ms());
        let part = self.world_part(TERRAIN_ID, (FACTORY_WRITER, op), &payload);
        let who = (PlayerId(FACTORY_WRITER), OpId(op), now, Digest(0));
        let logged = match self.log_parts(
            Ledger::Server,
            who,
            mw_journal::Handoff::None,
            vec![part],
            &[],
        ) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("mw-network: 设备外观写日志失败，下一刻重试：{e:?}");
                return false;
            }
        };
        let sent = self.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: FACTORY_WRITER,
            op,
            expected_revision: rev,
            payload,
        });
        match sent {
            Ok(_) => {
                for (pos, id) in edits
                    .into_iter()
                    .take(super::service::inspect::MAX_BATCH_RECORD)
                {
                    let name = self
                        .catalog
                        .block_names
                        .get(id.0 as usize)
                        .map_or("?", String::as_str);
                    let arr = [pos.x, pos.y, pos.z];
                    self.debug.inspect_log.record(
                        now,
                        mw_optrace::history::HistoryTarget::Block(arr),
                        mw_optrace::history::ChangeCause::Machine {
                            pos: arr,
                            kind: "look".into(),
                        },
                        format!("set {name}"),
                    );
                }
                chunks.into_iter().for_each(|c| self.mark_chunk_dirty(c));
                true
            }
            Err(e) => {
                self.void_logged(logged, who.0, who.1, now);
                eprintln!("mw-network: 设备外观写入被拒，下一刻重试：{e:?}");
                false
            }
        }
    }
}
