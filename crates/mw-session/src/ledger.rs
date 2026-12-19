//! 回执字节账本：按玩家和全服两级限制回执占用的内存，超限时淘汰。
//!
//! 淘汰只翻转回执槽位并释放载荷，**不碰任何 `OpTable`**。各表在下一次访问某个玩家前
//! 读到槽位已空，才把 `retired` 下界提到被淘汰的操作号，所以去重记录永远不丢，
//! 账本也不需要反向锁表。
mod metrics;
use crate::{OpId, PlayerId};
pub use metrics::ReceiptStats;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

/// 账本上限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerConfig {
    /// 每玩家回执字节上限。
    pub per_player: usize,
    /// 全服回执字节上限。
    pub total: usize,
    /// 每条回执的固定开销（操作号、摘要、映射节点），估算值。
    pub entry_overhead: usize,
}

impl Default for LedgerConfig {
    fn default() -> Self {
        Self {
            per_player: 16 << 20,
            total: 256 << 20,
            entry_overhead: 48,
        }
    }
}

impl LedgerConfig {
    /// 不限量，供不关心内存上限的独立 `OpTable` 使用。
    pub const fn unbounded() -> Self {
        Self {
            per_player: usize::MAX,
            total: usize::MAX,
            entry_overhead: 0,
        }
    }
}

/// 一条回执的内容：每玩家独有的头部，加可以在玩家之间共享的不可变回复体。
#[derive(Debug, PartialEq, Eq)]
pub struct Payload {
    head: Vec<u8>,
    body: Arc<[u8]>,
}

impl Payload {
    /// 头部加共享回复体。
    pub fn shared(head: Vec<u8>, body: Arc<[u8]>) -> Self {
        Self { head, body }
    }
    /// 只有头部、没有共享回复体。
    pub fn plain(bytes: Vec<u8>) -> Self {
        Self::shared(bytes, Arc::from(Vec::new()))
    }
    /// 每玩家独有的部分。
    pub fn head(&self) -> &[u8] {
        &self.head
    }
    /// 可共享的回复体。
    pub fn body(&self) -> &Arc<[u8]> {
        &self.body
    }
    /// 头部与回复体连起来的字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        [self.head.as_slice(), &self.body].concat()
    }
}

/// 重放时拿到的回执。持有载荷的引用，回执被淘汰后这份引用仍然有效。
#[derive(Clone, Debug)]
pub struct Receipt(pub(crate) Arc<Payload>);

impl Receipt {
    /// 每玩家独有的部分。
    pub fn head(&self) -> &[u8] {
        self.0.head()
    }
    /// 可共享的回复体。
    pub fn body(&self) -> &Arc<[u8]> {
        self.0.body()
    }
    /// 头部与回复体连起来的字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        self.0.to_bytes()
    }
}

impl PartialEq for Receipt {
    fn eq(&self, other: &Self) -> bool {
        self.to_bytes() == other.to_bytes()
    }
}
impl Eq for Receipt {}
impl From<&[u8]> for Receipt {
    fn from(bytes: &[u8]) -> Self {
        Self(Arc::new(Payload::plain(bytes.to_vec())))
    }
}

/// 回执槽位。载荷被淘汰后为空。
#[derive(Debug)]
pub(crate) struct Slot(Mutex<Option<Arc<Payload>>>);

impl Slot {
    pub(crate) fn get(&self) -> Option<Receipt> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .map(Receipt)
    }
    pub(crate) fn evicted(&self) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).is_none()
    }
    fn take(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
}

struct Entry {
    slot: Arc<Slot>,
    charge: usize,
    body: usize,
    body_len: usize,
}

#[derive(Default)]
struct Account {
    bytes: usize,
    // 服务名次小的先淘汰（场景回执先于命令回执），同名次内最小操作号先淘汰。
    entries: BTreeMap<(u8, OpId), Entry>,
}

#[derive(Default)]
struct Inner {
    total: usize,
    shared: HashMap<usize, usize>,
    players: HashMap<PlayerId, Account>,
    evictions: u64,
    shared_hits: u64,
    inserts: u64,
    locks: u64,
    contended: u64,
    wait_ns: u64,
}

/// 多个 `OpTable` 共用的回执账本。
pub struct ReceiptLedger {
    cfg: LedgerConfig,
    inner: Mutex<Inner>,
    metrics: metrics::Metrics,
}

impl ReceiptLedger {
    /// 按上限创建。
    pub fn new(cfg: LedgerConfig) -> Arc<Self> {
        Arc::new(Self {
            cfg,
            inner: Mutex::default(),
            metrics: metrics::Metrics::default(),
        })
    }

    /// 登记一条回执并按上限淘汰，返回它的槽位（可能已被淘汰）。
    pub(crate) fn insert(
        &self,
        rank: u8,
        player: PlayerId,
        op: OpId,
        payload: Payload,
    ) -> Arc<Slot> {
        let body_len = payload.body.len();
        let body = Arc::as_ptr(&payload.body) as *const u8 as usize;
        let charge = payload.head.len() + body_len + self.cfg.entry_overhead;
        let slot = Arc::new(Slot(Mutex::new(Some(Arc::new(payload)))));
        let mut g = self.lock();
        g.inserts += 1;
        let fresh = body_len > 0 && !g.shared.contains_key(&body);
        if body_len > 0 {
            *g.shared.entry(body).or_default() += 1;
            if !fresh {
                g.shared_hits += 1;
            }
        }
        g.total += charge - if fresh || body_len == 0 { 0 } else { body_len };
        let account = g.players.entry(player).or_default();
        account.bytes += charge;
        account.entries.insert(
            (rank, op),
            Entry {
                slot: slot.clone(),
                charge,
                body: if body_len > 0 { body } else { 0 },
                body_len,
            },
        );
        while g
            .players
            .get(&player)
            .is_some_and(|a| a.bytes > self.cfg.per_player)
            && g.evict_oldest(player)
        {}
        while g.total > self.cfg.total {
            let Some(victim) = g
                .players
                .iter()
                .filter(|(_, a)| !a.entries.is_empty())
                .max_by_key(|(p, a)| (a.bytes, std::cmp::Reverse(p.0)))
                .map(|(p, _)| *p)
            else {
                break;
            };
            g.evict_oldest(victim);
        }
        slot
    }

    /// 表自己删除回执（窗口裁剪、确认）时归还账目。已被淘汰的回执无需归还。
    pub(crate) fn remove(&self, rank: u8, player: PlayerId, op: OpId) {
        self.lock().release(player, (rank, op));
    }

    /// 当前全服回执字节数（共享回复体只计一次）。
    pub fn total_bytes(&self) -> usize {
        self.lock().total
    }
    /// 某玩家名下的回执字节数。
    pub fn player_bytes(&self, player: PlayerId) -> usize {
        self.lock().players.get(&player).map_or(0, |a| a.bytes)
    }
    /// 累计淘汰的回执条数。
    pub fn evictions(&self) -> u64 {
        self.lock().evictions
    }
    /// 累计复用已存在共享回复体的次数。
    pub fn shared_hits(&self) -> u64 {
        self.lock().shared_hits
    }
}

impl Inner {
    fn evict_oldest(&mut self, player: PlayerId) -> bool {
        let Some(key) = self
            .players
            .get(&player)
            .and_then(|a| a.entries.keys().next().copied())
        else {
            return false;
        };
        if let Some(entry) = self.release(player, key) {
            entry.slot.take();
            self.evictions += 1;
        }
        true
    }

    fn release(&mut self, player: PlayerId, key: (u8, OpId)) -> Option<Entry> {
        let account = self.players.get_mut(&player)?;
        let entry = account.entries.remove(&key)?;
        account.bytes -= entry.charge;
        let last_ref = entry.body_len > 0 && {
            let refs = self.shared.get_mut(&entry.body).expect("shared body");
            *refs -= 1;
            *refs == 0
        };
        if last_ref {
            self.shared.remove(&entry.body);
        }
        self.total -= entry.charge
            - if entry.body_len > 0 && !last_ref {
                entry.body_len
            } else {
                0
            };
        if account.entries.is_empty() {
            self.players.remove(&player);
        }
        Some(entry)
    }
}
