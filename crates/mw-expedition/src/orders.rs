//! 工程单贡献记名、并发乐观校验与去重交付状态。
//!
//! 规则：
//! - 每次被接收的交付都会记入对应贡献者名下（未认证调用者记为 `0`）。
//! - 并发超额物资绝不吞掉：[`OrderState::try_deliver`] 只收当前缺口，
//!   多余部分原样在 [`DeliveryReceipt::returned`] 中返回。
//! - 工程单竣工状态一旦达成即永久锁定，[`DeliveryReceipt::completed_now`]
//!   只在最后一件被接收的那一次返回 `true`。

use crate::rules::{Ledger, Requirement};
use std::collections::{BTreeMap, BTreeSet};

/// 单个订单最多保留的已处理请求号数量（防止无限增长）。
pub const MAX_SEEN_REQUESTS: usize = 256;
/// 单个订单最多保留的贡献者记录数量（用于存档解码有界校验）。
pub const MAX_CONTRIBUTORS: usize = 1024;

/// 一笔交付的结果回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeliveryReceipt {
    /// 本次实际计入工程单的件数。
    pub accepted: u32,
    /// 因超过缺口而原样退回、未被吞掉的件数。
    pub returned: u32,
    /// 本次交付是否恰好完成了整张工程单（整单生命期内至多一次为 `true`）。
    pub completed_now: bool,
    /// 本次操作后工程单的修订号。
    pub revision: u64,
    /// 是否命中了重复请求去重（命中时未改变任何状态）。
    pub duplicate: bool,
}

/// 乐观并发校验失败时的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderReject {
    /// 请求基于过期修订号，返回最新修订号与当前缺口。
    Stale {
        /// 当前修订号。
        current_rev: u64,
        /// 该物品当前剩余缺口。
        gap: u32,
    },
    /// 交付数量为 0。
    ZeroAmount,
    /// 物品不在工程单上。
    UnknownItem,
}

/// 带贡献记名、修订号、单次竣工锁与请求去重的工程单状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderState {
    ledger: Ledger,
    revision: u64,
    completed_once: bool,
    completed_at_ms: Option<u64>,
    contributions: BTreeMap<u64, u32>,
    seen_requests: BTreeSet<(u64, u64)>,
}

impl OrderState {
    /// 新建未交付的工程单状态。
    pub fn new(needs: &'static [Requirement]) -> Self {
        Self {
            ledger: Ledger::new(needs),
            revision: 0,
            completed_once: false,
            completed_at_ms: None,
            contributions: BTreeMap::new(),
            seen_requests: BTreeSet::new(),
        }
    }

    /// 底层缺口账本（只读）。
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// 各项（物品键、已交、总数）。
    pub fn rows(&self) -> impl Iterator<Item = (&'static str, u32, u32)> + '_ {
        self.ledger.rows()
    }

    /// 某物品当前缺口；不在单上的为 0。
    pub fn need(&self, item: &str) -> u32 {
        self.ledger.need(item)
    }

    /// 当前修订号。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 是否已竣工（锁定后恒为 `true`）。
    pub fn complete(&self) -> bool {
        self.completed_once || self.ledger.complete()
    }

    /// 首次竣工的游戏毫秒时刻。
    pub fn completed_at_ms(&self) -> Option<u64> {
        self.completed_at_ms
    }

    /// 全部贡献者累计已收件数（按贡献者 ID 升序）。
    pub fn contributions(&self) -> &BTreeMap<u64, u32> {
        &self.contributions
    }

    /// 某个贡献者累计已收件数。
    pub fn contribution_of(&self, contributor: u64) -> u32 {
        self.contributions.get(&contributor).copied().unwrap_or(0)
    }

    /// 已登记的请求去重键（按 `(贡献者, 请求号)` 升序）。
    pub fn seen_requests(&self) -> &BTreeSet<(u64, u64)> {
        &self.seen_requests
    }

    /// 严格交付：必须恰好不超过缺口，失败时不改状态（兼容既有 `store` 语义）。
    pub fn deliver_exact(
        &mut self,
        contributor: u64,
        item: &str,
        n: u32,
        at_ms: u64,
    ) -> Result<DeliveryReceipt, &'static str> {
        self.ledger.deliver(item, n)?;
        Ok(self.record_accepted(contributor, n, at_ms))
    }

    /// 并发安全交付：只接收当前缺口，超额部分在 `returned` 中原样退回；
    /// 最后一件仅触发一次 `completed_now = true`。
    pub fn try_deliver(
        &mut self,
        contributor: u64,
        item: &str,
        offered: u32,
        at_ms: u64,
    ) -> Result<DeliveryReceipt, OrderReject> {
        if offered == 0 {
            return Err(OrderReject::ZeroAmount);
        }
        if !self.ledger.rows().any(|(k, _, _)| k == item) {
            return Err(OrderReject::UnknownItem);
        }
        let gap = self.ledger.need(item);
        let accepted = offered.min(gap);
        let returned = offered - accepted;
        if accepted == 0 {
            return Ok(DeliveryReceipt {
                accepted: 0,
                returned,
                completed_now: false,
                revision: self.revision,
                duplicate: false,
            });
        }
        let _ = self.ledger.deliver(item, accepted);
        let mut receipt = self.record_accepted(contributor, accepted, at_ms);
        receipt.returned = returned;
        Ok(receipt)
    }

    /// 带修订号检查的并发安全交付：过期修订号整笔拒收并返回最新缺口。
    pub fn try_deliver_checked(
        &mut self,
        contributor: u64,
        expected_rev: u64,
        item: &str,
        offered: u32,
        at_ms: u64,
    ) -> Result<DeliveryReceipt, OrderReject> {
        if !self.ledger.rows().any(|(k, _, _)| k == item) {
            return Err(OrderReject::UnknownItem);
        }
        if offered == 0 {
            return Err(OrderReject::ZeroAmount);
        }
        if expected_rev != self.revision {
            return Err(OrderReject::Stale {
                current_rev: self.revision,
                gap: self.ledger.need(item),
            });
        }
        self.try_deliver(contributor, item, offered, at_ms)
    }

    /// 带 `(contributor, req_id)` 去重的并发安全交付：重复请求不重复计数也不重复竣工。
    pub fn submit_once(
        &mut self,
        contributor: u64,
        req_id: u64,
        item: &str,
        offered: u32,
        at_ms: u64,
    ) -> Result<DeliveryReceipt, OrderReject> {
        let key = (contributor, req_id);
        if self.seen_requests.contains(&key) {
            return Ok(DeliveryReceipt {
                accepted: 0,
                returned: 0,
                completed_now: false,
                revision: self.revision,
                duplicate: true,
            });
        }
        let receipt = self.try_deliver(contributor, item, offered, at_ms)?;
        if self.seen_requests.len() >= MAX_SEEN_REQUESTS {
            if let Some(oldest) = self.seen_requests.iter().next().copied() {
                self.seen_requests.remove(&oldest);
            }
        }
        self.seen_requests.insert(key);
        Ok(receipt)
    }

    fn record_accepted(&mut self, contributor: u64, accepted: u32, at_ms: u64) -> DeliveryReceipt {
        let entry = self.contributions.entry(contributor).or_insert(0);
        *entry = entry.saturating_add(accepted);
        self.revision = self.revision.saturating_add(1);
        let completed_now = !self.completed_once && self.ledger.complete();
        if completed_now {
            self.completed_once = true;
            self.completed_at_ms = Some(at_ms);
        }
        DeliveryReceipt {
            accepted,
            returned: 0,
            completed_now,
            revision: self.revision,
            duplicate: false,
        }
    }

    /// 从旧版只有 `Ledger` 的存档升级。
    pub fn from_ledger(ledger: Ledger) -> Self {
        let completed_once = ledger.complete();
        Self {
            ledger,
            revision: 0,
            completed_once,
            completed_at_ms: completed_once.then_some(0),
            contributions: BTreeMap::new(),
            seen_requests: BTreeSet::new(),
        }
    }

    /// 完整读档恢复并校验不变量。
    pub fn restore(
        ledger: Ledger,
        revision: u64,
        completed_once: bool,
        completed_at_ms: Option<u64>,
        contributions: BTreeMap<u64, u32>,
        seen_requests: BTreeSet<(u64, u64)>,
    ) -> Result<Self, &'static str> {
        if completed_once != completed_at_ms.is_some() {
            return Err("工程单竣工时间与标志不一致");
        }
        if ledger.complete() && !completed_once {
            return Err("已交齐的工程单缺少竣工标志");
        }
        if seen_requests.len() > MAX_SEEN_REQUESTS {
            return Err("已登记请求数量超出上限");
        }
        if contributions.len() > MAX_CONTRIBUTORS {
            return Err("贡献者记录数量超出上限");
        }
        Ok(Self {
            ledger,
            revision,
            completed_once,
            completed_at_ms,
            contributions,
            seen_requests,
        })
    }
}
