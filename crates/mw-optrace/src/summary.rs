//! 按操作归并事件，估往返时间和两端时钟差。

use crate::{Action, Event, Kind, Outcome, Reject};

/// 一次操作的各步时刻（微秒，记录器起点以来）。缺的步骤是 `None`。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OpSummary {
    /// 本机贯穿编号。
    pub trace: u64,
    /// 线上操作号，没发出就是 0。
    pub op: u64,
    /// 操作种类。
    pub action: Action,
    /// 结论。
    pub outcome: Outcome,
    /// 拒绝原因。
    pub reject: Option<Reject>,
    /// 按键。
    pub press: Option<u64>,
    /// 排队。
    pub queued: Option<u64>,
    /// 第一次发出。
    pub sent: Option<u64>,
    /// 联机线程拿到结论。
    pub reply: Option<u64>,
    /// 结论交到主线程。
    pub delivered: Option<u64>,
    /// 权威画面生效。
    pub effect: Option<u64>,
    /// 撤销预测。
    pub rollback: Option<u64>,
    /// 重发和核账的次数。
    pub retries: u32,
    /// 按键时本机看到的自己位置。
    pub own: Option<[f64; 3]>,
    /// 按键时本机看到的目标位置。
    pub target: Option<[f64; 3]>,
}

/// 按 `trace` 归并，顺序是各操作第一次出现的顺序。
pub fn summarize(events: &[Event]) -> Vec<OpSummary> {
    let mut out: Vec<OpSummary> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for e in events {
        let i = *index.entry(e.trace).or_insert_with(|| {
            out.push(OpSummary {
                trace: e.trace,
                action: e.action,
                ..Default::default()
            });
            out.len() - 1
        });
        let s = &mut out[i];
        if s.action == Action::Other {
            s.action = e.action;
        }
        if e.op != 0 {
            s.op = e.op;
        }
        if e.outcome != Outcome::None {
            s.outcome = e.outcome;
        }
        s.reject = e.reject.or(s.reject);
        s.own = e.own.or(s.own);
        s.target = e.target.or(s.target);
        let step = match e.kind {
            Kind::Press => &mut s.press,
            Kind::Queued => &mut s.queued,
            Kind::Sent => {
                s.retries += u32::from(s.sent.is_some());
                &mut s.sent
            }
            Kind::Query => {
                s.retries += 1;
                continue;
            }
            Kind::Reply => &mut s.reply,
            Kind::Delivered => &mut s.delivered,
            Kind::Effect => &mut s.effect,
            Kind::Rollback => &mut s.rollback,
        };
        step.get_or_insert(e.t_us);
    }
    out
}

/// 往返时间（微秒）的中位数。只算一次就成的操作，重发过的分不清回执对应哪一次。
pub fn round_trip(ops: &[OpSummary]) -> Option<u64> {
    let mut all: Vec<u64> = ops
        .iter()
        .filter(|o| o.retries == 0)
        .filter_map(|o| Some(o.reply?.saturating_sub(o.sent?)))
        .collect();
    all.sort_unstable();
    all.get(all.len() / 2).copied()
}

/// 一次对时：本机发出、服务端打时间戳、本机收到。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockSample {
    /// 本机发出时刻。
    pub sent_us: u64,
    /// 服务端时刻。
    pub server_us: u64,
    /// 本机收到时刻。
    pub reply_us: u64,
}

impl ClockSample {
    /// 从一次带服务端时间戳的回执事件取样。
    pub fn of(sent: &Event, reply: &Event) -> Option<Self> {
        (reply.server_us != 0 && sent.trace == reply.trace).then_some(Self {
            sent_us: sent.t_us,
            server_us: reply.server_us,
            reply_us: reply.t_us,
        })
    }
}

/// 服务端时钟减本机时钟（微秒）。取往返最短的样本，假设来回两程一样长，误差不超过那次往返的一半。
pub fn clock_offset(samples: &[ClockSample]) -> Option<i64> {
    let best = samples
        .iter()
        .filter(|s| s.reply_us >= s.sent_us)
        .min_by_key(|s| s.reply_us - s.sent_us)?;
    let middle = best.sent_us + (best.reply_us - best.sent_us) / 2;
    Some(best.server_us.wrapping_sub(middle) as i64)
}
