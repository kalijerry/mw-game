//! 宿主系统（物理、爆炸、工程单位）成批改地形与散落掉落的唯一入口：先落交接日志，再提交世界。
//!
//! 日志按修订核对重放。宿主写入不进日志的话，崩溃前玩家随后放的每一格都会因修订对不上而拒绝开服；
//! 掉落若比地形多活过一次崩溃，物品就凭空多出来，所以两者走同一本日志，地形在前。

use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::bulk::{encode, ChunkEdits, HOST_WRITER};
use super::terrain::TERRAIN_ID;
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_containers::ContainersStage;
use mw_mod_drops::{DropLocation, DROPS_ID};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_vault_host::VaultOp;

impl AuthorityState {
    /// 落地一批改动并标脏区块。世界拒收时返回 `false`，状态不变；日志写不进去则报错。
    pub(super) fn land_bulk(&mut self, edits: &ChunkEdits) -> Result<bool> {
        self.land_bulk_with(edits, ContainersStage::default())
    }

    /// 同 [`Self::land_bulk`]，并在同一条日志里提交箱子的变化：挖出的进箱、填方的料出箱，
    /// 崩溃恢复后要么都算数要么都不算。
    pub(super) fn land_bulk_with(
        &mut self,
        edits: &ChunkEdits,
        boxes: ContainersStage,
    ) -> Result<bool> {
        self.land_bulk_drawing(edits, boxes, None)
    }

    /// 同 [`Self::land_bulk_with`]，并从库网终端取料。取料操作由调用方按现货核对过，必须做得成。
    pub(super) fn land_bulk_drawing(
        &mut self,
        edits: &ChunkEdits,
        boxes: ContainersStage,
        net: Option<&([Coord; 3], VaultOp)>,
    ) -> Result<bool> {
        let done = self.land_host(TERRAIN_ID, HOST_WRITER, encode(edits), boxes, net)?;
        if done {
            for &pos in edits.keys() {
                self.mark_chunk_dirty(pos);
            }
        }
        Ok(done)
    }

    /// 在 `pos` 这一格散落 `count` 件世界物品表里的 `item`。
    pub(super) fn land_scatter(
        &mut self,
        writer: u64,
        pos: [Coord; 3],
        (item, count): (u32, u32),
    ) -> Result<bool> {
        let [x, y, z] = pos.map(|v| v * 1000 + 500);
        let payload = format!("scatter {x} {y} {z} {item} {count} 0").into_bytes();
        self.land_host(DROPS_ID, writer, payload, ContainersStage::default(), None)
    }

    /// 在空间 `space` 里的 `pos` 这一格散落一堆，跟着空间走。
    pub(super) fn land_scatter_in(
        &mut self,
        writer: u64,
        (space, pos): (u32, [Coord; 3]),
        (item, count): (u32, u32),
    ) -> Result<bool> {
        let [x, y, z] = pos.map(|v| v * 1000 + 500);
        let [vx, vy, vz] = scatter_in_vel_mm(space, pos, item, count);
        let loc = DropLocation::in_space(self.route.cur_dim.as_str(), space);
        let (dim, frame) = (&loc.dim, &loc.frame);
        let line = format!(
            "spawn_in {x} {y} {z} {vx} {vy} {vz} {item} {count} 400 {dim} 1 {space} {frame}"
        );
        let payload = line.into_bytes();
        self.land_host(DROPS_ID, writer, payload, ContainersStage::default(), None)
    }

    /// 经交接日志提交宿主侧掉落域写入（如掉落物离开载具或空间消失迁出）。
    pub(super) fn land_drops_host(&mut self, writer: u64, payload: Vec<u8>) -> Result<bool> {
        self.land_host(DROPS_ID, writer, payload, ContainersStage::default(), None)
    }

    fn land_host(
        &mut self,
        domain: &str,
        writer: u64,
        payload: Vec<u8>,
        boxes: ContainersStage,
        net: Option<&([Coord; 3], VaultOp)>,
    ) -> Result<bool> {
        let rev = self.world.revision(domain).context("host write domain")?;
        let (op, now) = (rev + 1, self.world.now_ms());
        let mut parts = vec![self.world_part(domain, (writer, op), &payload)];
        parts.extend(self.chest_part(&boxes));
        parts.extend(net.and_then(|(at, op)| self.vault_part(*at, op)));
        let who = (PlayerId(writer), OpId(op), now, Digest(0));
        let logged = self.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
        let sent = self.world.submit(RawCmd {
            target: domain.into(),
            player: writer,
            op,
            expected_revision: rev,
            payload,
        });
        if let Err(e) = sent {
            self.void_logged(logged, who.0, who.1, now);
            eprintln!("mw-network: 宿主写入 {domain} 被拒：{e:?}");
            return Ok(false);
        }
        // 世界写入已成功，箱子的提交不可失败。
        self.chests.commit(boxes, now);
        if let Some((at, op)) = net {
            let host = self.factory.as_mut();
            if !host.is_some_and(|f| f.vault_apply(*at, op)) {
                eprintln!("mw-network: 库网没能取出已核对的料：{op:?}");
            }
        }
        Ok(true)
    }
}

/// 载具/空间拆机掉落的温和确定性弹出初速（毫米/秒）。
fn scatter_in_vel_mm(space: u32, pos: [Coord; 3], item: u32, count: u32) -> [i64; 3] {
    let mut h = (pos[0] as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (pos[1] as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (pos[2] as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ (u64::from(space) << 32)
        ^ (u64::from(item) << 16)
        ^ u64::from(count);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    let angle = ((h >> 40) as f64 / (1u32 << 24) as f64) * std::f64::consts::TAU;
    let r = 0.55 + ((h & 0xFF) as f64 / 255.0) * 0.35;
    let vy = 1.9 + (((h >> 8) & 0xFF) as f64 / 255.0) * 0.6;
    [
        (angle.cos() * r * 1000.0).round() as i64,
        (vy * 1000.0).round() as i64,
        (angle.sin() * r * 1000.0).round() as i64,
    ]
}
