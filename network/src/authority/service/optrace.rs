//! 调试器用的操作记录（`MWO1`）：服务端按玩家各留最近若干次操作的时刻、位置和冷却，
//! 本人按操作号取回。默认只记房主；服主打开 `--op-trace shared` 后才记其他玩家、才给取。

use super::AuthorityService;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::state::AuthorityState;
use crate::authority::{LiveClient, Refusal};
use crate::{limits::REQUEST_DEADLINE, Mode, RequestError};
use anyhow::{ensure, Context, Result};
use mw_optrace::{decode_server, encode_server, Action, Outcome, Reject, ServerOp};
use mw_session::{OpId, PlayerId};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio::io::{AsyncRead, AsyncReadExt};

pub(crate) const OPTRACE_REQUEST: &[u8; 4] = b"MWJ2";
/// 每个玩家留多少条。
const KEEP: usize = 256;
/// 一次最多取多少条。
pub const MAX_OP_RECORDS: usize = 64;

/// 网络线程和模拟线程共用的记录表。
#[derive(Debug, Default)]
pub(in crate::authority) struct OpRecords {
    shared: AtomicBool,
    held: Mutex<BTreeMap<PlayerId, VecDeque<ServerOp>>>,
}

impl OpRecords {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<PlayerId, VecDeque<ServerOp>>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn allows(&self, is_host: bool) -> bool {
        is_host || self.shared.load(Ordering::Relaxed)
    }

    pub(in crate::authority) fn is_shared(&self) -> bool {
        self.shared.load(Ordering::Relaxed)
    }

    /// 收到请求。同号重发保留第一次的记录。
    fn received(&self, player: PlayerId, op: OpId, at_us: u64) {
        let mut held = self.lock();
        let ring = held.entry(player).or_default();
        if ring.iter().any(|r| r.op == op.0) {
            return;
        }
        if ring.len() == KEEP {
            ring.pop_front();
        }
        ring.push_back(ServerOp {
            op: op.0,
            received_us: at_us,
            ..ServerOp::default()
        });
    }

    /// 改还没判完的那一条；没有就什么也不做。
    fn open(&self, player: PlayerId, op: OpId, change: impl FnOnce(&mut ServerOp)) {
        let mut held = self.lock();
        let found = held.get_mut(&player).and_then(|ring| {
            ring.iter_mut()
                .rev()
                .find(|r| r.op == op.0 && r.ended_us == 0)
        });
        if let Some(record) = found {
            change(record);
        }
    }

    /// 封存“未执行”时记下原因。
    pub(in crate::authority) fn refused(&self, player: PlayerId, op: OpId, why: Refusal) {
        self.open(player, op, |r| {
            r.reject = Some(Reject {
                rule: why.rule as u16,
                actual: why.actual as f64,
                limit: why.limit as f64,
                object: why.object,
            });
        });
    }

    fn pick(&self, player: PlayerId, ops: &[u64]) -> Vec<ServerOp> {
        let held = self.lock();
        let ring = held.get(&player).into_iter().flatten();
        ring.filter(|r| ops.contains(&r.op)).copied().collect()
    }
}

fn now_us(st: &AuthorityState) -> u64 {
    st.server.started.elapsed().as_micros() as u64
}

/// 开始判定：记下此刻认定的位置和冷却。返回值交给 [`finish`]。
pub(in crate::authority) fn begin(
    st: &AuthorityState,
    ticket: &[u8; 32],
    op: OpId,
    cmd: &AuthorityCommand,
) -> Option<PlayerId> {
    let (player, _) = st.grants.authorize_any(ticket)?;
    if !st.debug.op_records.allows(st.grants.is_host(player)) {
        return None;
    }
    use AuthorityCommand as C;
    let (action, target) = match cmd {
        C::Attack { actor_id, .. } => (Action::Attack, st.actor_feet(*actor_id)),
        C::Shoot { .. } => (Action::Shoot, None),
        C::Break { pos, .. } => (Action::Break, Some(pos.map(|v| v as f64))),
        C::PlaceBlock { pos, .. } => (Action::Place, Some(pos.map(|v| v as f64))),
        C::Use { .. } | C::Interact { .. } | C::Door { .. } => (Action::Use, None),
        C::Inv { .. } | C::Container { .. } | C::Craft { .. } => (Action::Inventory, None),
        _ => (Action::Other, None),
    };
    let cooldown = match action {
        Action::Attack => st.attack_cooldown_left(player),
        _ => None,
    };
    let (started, game, own) = (now_us(st), st.world.now_ms(), st.player_feet(player));
    st.debug.op_records.open(player, op, |r| {
        (r.started_us, r.game_ms, r.action) = (started, game, action);
        (r.own, r.target, r.cooldown_left_ms) = (own, target, cooldown);
    });
    Some(player)
}

/// 判定完：记下结论。
pub(in crate::authority) fn finish(
    st: &AuthorityState,
    watched: Option<PlayerId>,
    op: OpId,
    result: &Result<CommandReceipt>,
) {
    let Some(player) = watched else {
        return;
    };
    let outcome = match result {
        Ok(_) => Outcome::Applied,
        Err(e) if RequestError::of(e) == Some(RequestError::Rejected) => Outcome::NotExecuted,
        Err(_) => Outcome::Unknown,
    };
    let ended = now_us(st);
    st.debug.op_records.open(player, op, |r| {
        (r.ended_us, r.outcome) = (ended, outcome);
    });
}

impl AuthorityService {
    /// 是否记录并交给房主以外的玩家。默认否。
    pub fn share_op_records(&self, shared: bool) {
        self.op_records.shared.store(shared, Ordering::Relaxed);
    }

    pub(in crate::authority) fn note_received(&self, player: PlayerId, op: OpId) {
        if self.op_records.allows(self.grants.is_host(player)) {
            let at = self.started.elapsed().as_micros() as u64;
            self.op_records.received(player, op, at);
        }
    }

    pub(crate) async fn respond_op_records(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let player = self.check_player_access(&ticket)?;
        let count = usize::from(reader.read_u16_le().await?);
        ensure!(count <= MAX_OP_RECORDS, "too many operation records asked");
        let mut ops = vec![0u64; count];
        for op in &mut ops {
            *op = reader.read_u64_le().await?;
        }
        if !self.op_records.allows(self.grants.is_host(player)) {
            return Ok(vec![0]);
        }
        let mut reply = vec![1];
        reply.extend(encode_server(&self.op_records.pick(player, &ops)));
        Ok(reply)
    }
}

impl LiveClient {
    /// 取回自己这些操作的服务端记录，只问前 [`MAX_OP_RECORDS`] 个。
    /// 服务端没授权返回 `None`；服务端太旧、认不出请求则报错。
    pub async fn fetch_op_records(&self, mode: Mode, ops: &[u64]) -> Result<Option<Vec<ServerOp>>> {
        let ops = &ops[..ops.len().min(MAX_OP_RECORDS)];
        let mut req = OPTRACE_REQUEST.to_vec();
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&(ops.len() as u16).to_le_bytes());
        for op in ops {
            req.extend_from_slice(&op.to_le_bytes());
        }
        let (_, reply) = self.session().request(mode, &req).await?;
        let mut bytes = Vec::new();
        let most = (MAX_OP_RECORDS * mw_optrace::SERVER_RECORD_BYTES + 1) as u64;
        let mut reply = reply.take(most);
        tokio::time::timeout(REQUEST_DEADLINE, reply.read_to_end(&mut bytes))
            .await
            .context("operation record request timed out")??;
        match bytes.split_first() {
            Some((0, _)) => Ok(None),
            Some((1, body)) => Ok(Some(decode_server(body)?)),
            _ => anyhow::bail!("bad operation record reply"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一次操作的记账耗时（环已满时最慢）。手动看数字：`--ignored --nocapture`。
    #[test]
    #[ignore = "手动测量"]
    fn cost_of_recording_one_operation() {
        let records = OpRecords::default();
        let player = PlayerId(1);
        let rounds = 200_000u64;
        let start = std::time::Instant::now();
        for op in 1..=rounds {
            records.received(player, OpId(op), op);
            records.open(player, OpId(op), |r| r.started_us = op);
            records.open(player, OpId(op), |r| r.ended_us = op);
        }
        let each = start.elapsed().as_nanos() / u128::from(rounds);
        println!("per operation: {each} ns");
    }
}
