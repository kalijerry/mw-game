use crate::ledger::{LedgerConfig, Payload, ReceiptLedger, Slot};
use crate::{Digest, OpId, PlayerId, Receipt, SessionError};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, PartialEq, Eq)]
pub enum Admit {
    New,
    Replay(Receipt),
    InFlight,
    Conflict,
    Stale { floor: OpId },
    Invalid,
}

#[derive(Default, Debug)]
pub(crate) struct History {
    // Inclusive. It remains possible to retire u64::MAX without wrapping to zero.
    pub retired: u64,
    pub done: BTreeMap<OpId, (Digest, Arc<Slot>)>,
    running: BTreeMap<OpId, Digest>,
}

impl History {
    fn floor(&self) -> OpId {
        OpId(self.retired.saturating_add(1))
    }
    /// 回执被账本淘汰的最大操作号。`retired` 只增不减，淘汰就是把下界提到它。
    fn evicted_floor(&self) -> u64 {
        self.done
            .iter()
            .filter(|(_, (_, slot))| slot.evicted())
            .map(|(op, _)| op.0)
            .max()
            .unwrap_or(0)
    }
}

/// Save together with the inventory state after commit. An unfinished transaction
/// must have no persistent side effects. Only the retired prefix and receipts persist.
#[derive(Debug)]
pub struct OpTable {
    pub(crate) window: usize,
    pub(crate) players: BTreeMap<PlayerId, History>,
    pub(crate) ledger: Arc<ReceiptLedger>,
    pub(crate) rank: u8,
}

impl std::fmt::Debug for ReceiptLedger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReceiptLedger")
    }
}

impl Default for OpTable {
    fn default() -> Self {
        Self::new(128)
    }
}

impl OpTable {
    /// 不限字节的独立表，窗口按条数裁剪。
    pub fn new(window: usize) -> Self {
        Self::with_ledger(window, ReceiptLedger::new(LedgerConfig::unbounded()), 0)
    }

    /// 接入共享账本。`rank` 小的服务先被淘汰（场景回执先于命令回执）。
    pub fn with_ledger(window: usize, ledger: Arc<ReceiptLedger>, rank: u8) -> Self {
        Self {
            window,
            players: BTreeMap::new(),
            ledger,
            rank,
        }
    }

    /// 把被账本淘汰的回执折进 `retired`，并归还下界以内回执的账目。
    pub(crate) fn settle(&mut self, p: PlayerId) {
        let (ledger, rank) = (self.ledger.clone(), self.rank);
        if let Some(h) = self.players.get_mut(&p) {
            h.retired = h.retired.max(h.evicted_floor());
            while let Some((op, (_, slot))) = h.done.first_key_value() {
                if op.0 > h.retired {
                    break;
                }
                if !slot.evicted() {
                    ledger.remove(rank, p, *op);
                }
                h.done.pop_first();
            }
        }
    }

    pub(crate) fn trim(&mut self, p: PlayerId) {
        let (ledger, rank, window) = (self.ledger.clone(), self.rank, self.window);
        if let Some(h) = self.players.get_mut(&p) {
            while h.done.len() > window {
                if let Some((op, (_, slot))) = h.done.pop_first() {
                    if !slot.evicted() {
                        ledger.remove(rank, p, op);
                    }
                    h.retired = h.retired.max(op.0);
                }
            }
        }
    }

    pub fn floor(&self, p: PlayerId) -> OpId {
        self.players.get(&p).map_or(OpId(1), |h| {
            OpId(h.retired.max(h.evicted_floor()).saturating_add(1))
        })
    }

    pub fn admit(&mut self, p: PlayerId, op: OpId, d: Digest) -> Admit {
        let result = self.check(p, op, d);
        self.ledger.record(&result);
        result
    }

    fn check(&mut self, p: PlayerId, op: OpId, d: Digest) -> Admit {
        if op.0 == 0 {
            return Admit::Invalid;
        }
        self.players.entry(p).or_default();
        self.settle(p);
        let h = self.players.get_mut(&p).expect("entry");
        if op.0 <= h.retired {
            return Admit::Stale { floor: h.floor() };
        }
        if let Some((old, slot)) = h.done.get(&op) {
            return match slot.get() {
                Some(receipt) if *old == d => Admit::Replay(receipt),
                Some(_) => Admit::Conflict,
                // 并发淘汰刚好发生在 settle 之后：按已退役处理。
                None => {
                    h.retired = h.retired.max(op.0);
                    Admit::Stale { floor: h.floor() }
                }
            };
        }
        if let Some(old) = h.running.get(&op) {
            return if *old == d {
                Admit::InFlight
            } else {
                Admit::Conflict
            };
        }
        h.running.insert(op, d);
        Admit::New
    }

    pub fn commit(&mut self, p: PlayerId, op: OpId, result: Vec<u8>) -> Result<(), SessionError> {
        self.commit_payload(p, op, Payload::plain(result))
    }

    /// 提交带共享回复体的回执：头部归这个玩家，回复体可以被多个玩家的回执共用。
    pub fn commit_shared(
        &mut self,
        p: PlayerId,
        op: OpId,
        head: Vec<u8>,
        body: Arc<[u8]>,
    ) -> Result<(), SessionError> {
        self.commit_payload(p, op, Payload::shared(head, body))
    }

    fn commit_payload(
        &mut self,
        p: PlayerId,
        op: OpId,
        payload: Payload,
    ) -> Result<(), SessionError> {
        let h = self.players.get_mut(&p).ok_or(SessionError::NotInFlight)?;
        let d = h.running.remove(&op).ok_or(SessionError::NotInFlight)?;
        // Out-of-order completions can retire an earlier operation while it runs.
        if op.0 > h.retired {
            let slot = self.ledger.insert(self.rank, p, op, payload);
            h.done.insert(op, (d, slot));
            self.trim(p);
        }
        self.settle(p);
        Ok(())
    }

    /// Use only after rolling back all side effects.
    pub fn abort(&mut self, p: PlayerId, op: OpId) {
        if let Some(h) = self.players.get_mut(&p) {
            h.running.remove(&op);
            if h.running.is_empty() && h.done.is_empty() && h.retired == 0 {
                self.players.remove(&p);
            }
        }
    }

    /// The client promises never to request a new operation within this prefix.
    pub fn ack(&mut self, p: PlayerId, up_to: OpId) {
        if up_to.0 == 0 {
            return;
        }
        self.players.entry(p).or_default();
        self.settle(p);
        let h = self.players.get_mut(&p).expect("entry");
        if h.retired >= up_to.0 {
            return;
        }
        h.retired = up_to.0;
        self.settle(p);
    }
}
