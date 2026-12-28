//! 调试器用的状态检查与改动来源记录（`MWJ3`）：
//! 固定容量环形缓冲，只在提交处记方块/实体来源与游戏时刻。
//! 默认只记并允许房主取；服主打开共享后其他玩家才可取。

use super::AuthorityService;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::LiveClient;
use crate::{limits::REQUEST_DEADLINE, Mode};
use anyhow::{bail, Context, Result};
use mw_coord::Coord;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_optrace::history::{
    decode_snapshot, decode_target, encode_snapshot, encode_target, ChangeCause, ChangeRing,
    DropInspect, HistoryTarget, InspectSnapshot, MobInspect, DEFAULT_HISTORY_CAPACITY,
};
use mw_world::BlockPos;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

/// 调试器状态检查与来源查询协议标识。
pub(crate) const INSPECT_REQUEST: &[u8; 4] = b"MWJ3";
/// 单次快照附带的最近改动条数上限。
pub const MAX_INSPECT_HISTORY: usize = 32;
/// 一次成批提交最多写入环形缓冲的格数，避免超大爆炸刷掉全部近期记录。
pub(in crate::authority) const MAX_BATCH_RECORD: usize = 256;
/// 请求体最大字节数（1 字节目标类型 + 至多 24 字节坐标）。
const MAX_TARGET_BYTES: usize = 32;
/// 回复体最大字节数。
const MAX_REPLY_BYTES: u64 = 128 * 1024;

/// 网络线程与模拟线程共用的改动来源环形缓冲。
#[derive(Debug)]
pub(in crate::authority) struct HistoryLog {
    enabled: AtomicBool,
    shared: AtomicBool,
    ring: Mutex<ChangeRing>,
}

impl Default for HistoryLog {
    fn default() -> Self {
        Self::new(DEFAULT_HISTORY_CAPACITY)
    }
}

impl HistoryLog {
    pub(in crate::authority) fn new(capacity: usize) -> Self {
        Self {
            enabled: AtomicBool::new(true),
            shared: AtomicBool::new(false),
            ring: Mutex::new(ChangeRing::new(capacity)),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ChangeRing> {
        self.ring.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(in crate::authority) fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub(in crate::authority) fn allows(&self, is_host: bool, optrace_shared: bool) -> bool {
        is_host || optrace_shared || self.shared.load(Ordering::Relaxed)
    }

    pub(in crate::authority) fn record(
        &self,
        game_ms: u64,
        target: HistoryTarget,
        cause: ChangeCause,
        detail: impl Into<String>,
    ) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        self.lock().push(game_ms, target, cause, detail);
    }

    pub(in crate::authority) fn for_target(
        &self,
        target: HistoryTarget,
        limit: usize,
    ) -> Vec<mw_optrace::history::ChangeRecord> {
        self.lock().for_target(target, limit)
    }

    #[cfg(test)]
    pub(in crate::authority) fn len(&self) -> usize {
        self.lock().len()
    }
}

/// 在模拟线程上回答一次检查请求：校验票据与权限后读当下状态与改动来源。
pub(in crate::authority) fn answer(
    st: &AuthorityState,
    ticket: &[u8; 32],
    target: HistoryTarget,
) -> Result<Option<InspectSnapshot>> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("inspect access denied")?;
    let is_host = st.grants.is_host(player);
    if !st
        .debug
        .inspect_log
        .allows(is_host, st.debug.op_records.is_shared())
    {
        return Ok(None);
    }
    Ok(Some(snapshot(st, target)))
}

/// 采集指定目标此刻的只读状态与最近改动来源（不推进任何模拟）。
pub(in crate::authority) fn snapshot(
    st: &AuthorityState,
    target: HistoryTarget,
) -> InspectSnapshot {
    let now_ms = st.world.now_ms();
    let mut snap = InspectSnapshot::new(target, now_ms);
    snap.history = st.debug.inspect_log.for_target(target, MAX_INSPECT_HISTORY);
    match target {
        HistoryTarget::Block(pos) => fill_block(st, pos, &mut snap),
        HistoryTarget::Entity(id) => fill_mob(st, now_ms, id, &mut snap),
        HistoryTarget::Drop(id) => fill_drop(st, id, &mut snap),
    }
    snap
}

fn fill_block(st: &AuthorityState, pos: [Coord; 3], snap: &mut InspectSnapshot) {
    let block_pos = BlockPos::new(pos[0], pos[1], pos[2]);
    let chunk_pos = block_pos.chunk();
    let chunk_rev = st
        .chunk_revs
        .get(&[chunk_pos.x, chunk_pos.y, chunk_pos.z])
        .copied()
        .unwrap_or(0);
    snap.state_lines
        .push(("chunk_rev".into(), chunk_rev.to_string()));
    let terrain = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
    let block_name = terrain.and_then(|(_, t)| {
        let id = t.chunks.get(&chunk_pos)?.get(block_pos.local());
        st.catalog.block_names.get(id.0 as usize).cloned()
    });
    match block_name {
        Some(name) => snap.state_lines.push(("id".into(), name)),
        None => snap.state_lines.push(("state".into(), "unloaded".into())),
    }
    let has_machine = st
        .factory
        .as_ref()
        .is_some_and(|f| f.window_for(pos, |_| true).is_some());
    if has_machine {
        snap.state_lines.push(("machine".into(), "true".into()));
    }
}

fn fill_mob(st: &AuthorityState, now_ms: u64, id: u64, snap: &mut InspectSnapshot) {
    let Some(base) = st.wildlife.inspect_actor_base(id) else {
        snap.state_lines.push(("state".into(), "not_found".into()));
        return;
    };
    let status = st.combat_mob_status(now_ms, id);
    let (hp, max_hp, cooldown_left_ms, target) = match status {
        Some((hp, max_hp, cd, tgt)) => (Some(hp), Some(max_hp), Some(cd), tgt),
        None => (None, None, None, None),
    };
    snap.mob = Some(MobInspect {
        id,
        kind: base.kind,
        pos_mm: base.pos_mm,
        vel_mm_s: base.vel_mm_s,
        hp,
        max_hp,
        cooldown_left_ms,
        target,
        down: base.down,
        hurt_seq: base.hurt_seq,
        extra: Vec::new(),
    });
}

fn fill_drop(st: &AuthorityState, id: u64, snap: &mut InspectSnapshot) {
    let Some((_, drops)) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
        snap.state_lines.push(("state".into(), "no_drops".into()));
        return;
    };
    let Some(view) = drops.drops.iter().find(|d| d.id == id) else {
        snap.state_lines.push(("state".into(), "not_found".into()));
        return;
    };
    let item_name = st
        .catalog
        .items
        .names()
        .get(view.item as usize)
        .cloned()
        .unwrap_or_else(|| format!("item:{}", view.item));
    snap.drop = Some(DropInspect {
        id: view.id,
        item: view.item,
        item_name,
        count: view.count,
        pos_mm: view.pos.map(|v| (v * 1000.0).round() as i64),
        age_ms: (view.age.max(0.0) * 1000.0).round() as u64,
        pickup_delay_ms: (view.delay.max(0.0) * 1000.0).round() as u64,
    });
}

impl AuthorityService {
    /// 是否允许房主以外的玩家读取状态检查与改动来源记录。默认否。
    pub fn share_inspect_records(&self, shared: bool) {
        self.inspect_log.shared.store(shared, Ordering::Relaxed);
    }

    pub(crate) async fn respond_inspect(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let player = self.check_player_access(&ticket)?;
        let mut body = Vec::new();
        reader
            .take((MAX_TARGET_BYTES + 1) as u64)
            .read_to_end(&mut body)
            .await?;
        if body.len() > MAX_TARGET_BYTES {
            bail!("inspect target too large");
        }
        let (target, rest) = decode_target(&body).context("bad inspect target")?;
        if !rest.is_empty() {
            bail!("trailing inspect target bytes");
        }
        if !self
            .inspect_log
            .allows(self.grants.is_host(player), self.op_records.is_shared())
        {
            return Ok(vec![0]);
        }
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(crate::authority::state::SimRequest::InspectQuery {
                ticket,
                target,
                reply,
            })?;
        match rx.await.context("authority stopped")?? {
            None => Ok(vec![0]),
            Some(snap) => {
                let mut out = vec![1];
                out.extend(encode_snapshot(&snap));
                Ok(out)
            }
        }
    }
}

impl LiveClient {
    /// 向权威服务端查询某个方块、生物或掉落物的实时状态与最近改动来源。
    /// 服务端未授权返回 `Ok(None)`。
    pub async fn fetch_inspect(
        &self,
        mode: Mode,
        target: HistoryTarget,
    ) -> Result<Option<InspectSnapshot>> {
        let mut req = INSPECT_REQUEST.to_vec();
        req.extend_from_slice(&self.ticket);
        encode_target(target, &mut req);
        let (_, reply) = self.session().request(mode, &req).await?;
        let mut bytes = Vec::new();
        let mut reply = reply.take(MAX_REPLY_BYTES);
        tokio::time::timeout(REQUEST_DEADLINE, reply.read_to_end(&mut bytes))
            .await
            .context("inspect request timed out")??;
        match bytes.split_first() {
            Some((0, _)) => Ok(None),
            Some((1, body)) => Ok(Some(decode_snapshot(body)?)),
            _ => bail!("bad inspect reply"),
        }
    }
}

#[cfg(test)]
mod tests;
