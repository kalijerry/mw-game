//! 安全站登记台：主路复明工程单。交齐后逐秒读路灯，把还灭着的点亮。
//! 支持贡献记名、并发防吞超额交付与返回报告只读摘要。

use crate::{codec, codec_ext};
use mw_expedition::map::{offset, DEPOT, DEPOT_AT, LAMPS, LAMP_OFF, LAMP_ON};
use mw_expedition::orders::OrderState;
use mw_expedition::report::{BatchEvent, BatchEventKind, ReportLog, StopReason};
use mw_expedition::rules::LIGHTING;
use mw_runtime::sites::world_link::{Outbox, Stocked, WorldRequest, WorldRequests};
use mw_runtime::sites::{next_second, parse, Site};
use std::collections::BTreeMap;
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const DEPOT_ID: &str = DEPOT;

/// 登记台状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Depot {
    order: OrderState,
    /// 四盏灯都亮过了。
    lit: bool,
    outbox: Outbox,
    last_ms: u64,
    report: ReportLog,
}

/// 登记台的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepotView {
    /// 各项（物品键、已交、总数）。
    pub rows: Vec<(&'static str, u32, u32)>,
    /// 路灯已点亮。
    pub lit: bool,
    /// 工程单修订号。
    pub revision: u64,
    /// 是否已达成单次竣工锁。
    pub completed_once: bool,
    /// 首次竣工的游戏毫秒时刻。
    pub completed_at_ms: Option<u64>,
    /// 各贡献者累计已收件数。
    pub contributions: BTreeMap<u64, u32>,
    /// 返回报告只读日志。
    pub report: ReportLog,
    requests: Vec<WorldRequest>,
}

impl Depot {
    fn waiting(&self) -> bool {
        self.order.complete() && !self.lit
    }

    fn answer(&mut self, args: &[&str]) -> Result<(), String> {
        let (offsets, names) = self.outbox.take_read(args)?;
        if names.iter().all(|n| n == LAMP_ON) {
            self.lit = true;
            self.report.set_stop(StopReason::None, self.last_ms);
        }
        for (o, name) in offsets.iter().zip(&names) {
            if name == LAMP_OFF {
                self.outbox.write(*o, LAMP_ON, Some(LAMP_OFF))?;
            }
        }
        Ok(())
    }

    fn record_delivery(&mut self, actor: u64, accepted: u32) {
        if accepted > 0 {
            self.report.push(BatchEvent {
                at_ms: self.last_ms,
                kind: BatchEventKind::Delivered,
                actor,
                qty: accepted,
                reason: StopReason::None,
            });
        }
        if self.order.complete() && !self.lit {
            self.report.set_stop(StopReason::None, self.last_ms);
        }
    }
}

impl Site for Depot {
    const ID: &'static str = DEPOT_ID;
    type View = DepotView;

    fn place(_: &[&str]) -> Result<Self, String> {
        let mut report = ReportLog::new();
        report.set_stop(StopReason::MissingParts, 0);
        Ok(Self {
            order: OrderState::new(&LIGHTING),
            lit: false,
            outbox: Outbox::default(),
            last_ms: 0,
            report,
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        self.edit_by(None, op, args)
    }

    fn edit_by(&mut self, player: Option<u64>, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let actor = player.unwrap_or(0);
        match (op, args) {
            ("store", [item, n]) => {
                let r = self
                    .order
                    .deliver_exact(actor, item, parse(n)?, self.last_ms)?;
                self.record_delivery(actor, r.accepted);
                Ok(Vec::new())
            }
            ("offer", [item, n]) => {
                let r = self
                    .order
                    .try_deliver(actor, item, parse(n)?, self.last_ms)
                    .map_err(|_| "交付参数无效")?;
                self.record_delivery(actor, r.accepted);
                Ok(codec::put_receipt(
                    r.accepted,
                    r.returned,
                    r.completed_now,
                    r.duplicate,
                    r.revision,
                ))
            }
            ("offer", [item, n, req_id]) => {
                let r = self
                    .order
                    .submit_once(actor, parse(req_id)?, item, parse(n)?, self.last_ms)
                    .map_err(|_| "交付参数无效")?;
                self.record_delivery(actor, r.accepted);
                Ok(codec::put_receipt(
                    r.accepted,
                    r.returned,
                    r.completed_now,
                    r.duplicate,
                    r.revision,
                ))
            }
            ("world", _) => {
                self.answer(args)?;
                Ok(Vec::new())
            }
            ("done", _) => {
                drop(self.outbox.take_write(args)?);
                Ok(Vec::new())
            }
            _ => Err("登记台命令无效".into()),
        }
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        self.waiting().then(|| next_second(now)).flatten()
    }

    fn advance(&mut self, _: u64, to: u64, _: u64) -> bool {
        self.last_ms = self.last_ms.max(to);
        if !self.waiting() || !self.outbox.pending().is_empty() {
            return false;
        }
        let cells = LAMPS.iter().map(|&l| offset(DEPOT_AT, l)).collect();
        self.outbox.read(cells).is_ok()
    }

    fn view(&self) -> DepotView {
        DepotView {
            rows: self.order.rows().collect(),
            lit: self.lit,
            revision: self.order.revision(),
            completed_once: self.order.complete(),
            completed_at_ms: self.order.completed_at_ms(),
            contributions: self.order.contributions().clone(),
            report: self.report.clone(),
            requests: self.outbox.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.lit)];
        codec::put_ledger(&mut out, self.order.ledger());
        self.outbox.encode_into(&mut out);
        out.push(codec::EXT_TAG);
        codec::put_order_meta(&mut out, &self.order);
        codec::put_u64(&mut out, self.last_ms);
        codec_ext::put_report(&mut out, &self.report);
        out
    }

    fn decode(mut bytes: &[u8]) -> Result<Self, String> {
        let b = &mut bytes;
        let lit = codec::flag(b)?;
        let base = codec::ledger(b, &LIGHTING)?;
        let outbox = Outbox::decode_from(b)?;
        let (order, last_ms, report) = if b.is_empty() {
            (OrderState::from_ledger(base), 0, ReportLog::new())
        } else {
            if codec::byte(b)? != codec::EXT_TAG {
                return Err("登记台存档尾部多余".into());
            }
            let order = codec::order_meta(b, base)?;
            let last_ms = codec::u64_le(b)?;
            let report = codec_ext::report(b)?;
            if !b.is_empty() {
                return Err("登记台存档尾部多余".into());
            }
            (order, last_ms, report)
        };
        Ok(Self {
            order,
            lit,
            outbox,
            last_ms,
            report,
        })
    }
}

impl WorldRequests for DepotView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl Stocked for DepotView {
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }
    fn accepts(&self, item: &str) -> u64 {
        self.rows
            .iter()
            .find(|r| r.0 == item)
            .map_or(0, |r| u64::from(r.2 - r.1))
    }
}
