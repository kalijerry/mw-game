//! 把服务端记录并进文本的操作行：时间花在哪一段、服务端认定的位置和冷却。

use crate::text::{meters, ms, pos, Line};
use crate::{server_offset, OpSummary, Reject, ServerOp};
use std::collections::HashMap;

pub(crate) struct ServerView<'a> {
    records: HashMap<u64, &'a ServerOp>,
    offset: Option<i64>,
}

impl<'a> ServerView<'a> {
    pub(crate) fn new(ops: &[OpSummary], records: &'a [ServerOp]) -> Self {
        let mut by_op = HashMap::new();
        for r in records.iter().filter(|r| r.op != 0) {
            by_op.insert(r.op, r);
        }
        Self {
            offset: server_offset(ops, records),
            records: by_op,
        }
    }

    fn record(&self, o: &OpSummary) -> Option<&'a ServerOp> {
        self.records.get(&o.op).copied()
    }

    /// 客户端没拿到原因时用服务端记的。
    pub(crate) fn reject(&self, o: &OpSummary) -> Option<Reject> {
        self.record(o)?.reject
    }

    /// 加上服务端字段和 `slowest_step=`：这次操作耗时最长的一段。
    pub(crate) fn annotate(&self, line: Line, o: &OpSummary) -> Line {
        let Some(r) = self.record(o) else {
            return line;
        };
        let gap = |from: u64, to: u64| (from != 0).then(|| to.checked_sub(from))?;
        // 服务端时刻换到客户端记录时钟上。
        let local = |server: u64| server.checked_add_signed(-self.offset?);
        let steps = [
            ("client_queue", gap_of(o.press.or(o.queued), o.sent)),
            ("net_up", gap_of(o.sent, local(r.received_us))),
            ("server_queue", gap(r.received_us, r.started_us)),
            ("server_run", gap(r.started_us, r.ended_us)),
            ("net_down", gap_of(local(r.ended_us), o.reply)),
            ("to_main", gap_of(o.reply, o.delivered)),
            ("to_screen", gap_of(o.delivered, o.effect)),
        ];
        let slowest = steps
            .iter()
            .filter_map(|&(name, us)| Some((us?, name)))
            .max();
        let dist = r.own.zip(r.target).map(|(a, b)| {
            let square: f64 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
            meters(square.sqrt())
        });
        line.maybe("net_up", steps[1].1.map(ms))
            .maybe("srv_queue", steps[2].1.map(ms))
            .maybe("srv_run", steps[3].1.map(ms))
            .maybe("net_down", steps[4].1.map(ms))
            .maybe("slowest_step", slowest.map(|(_, name)| name))
            .field("srv_game", ms(r.game_ms.saturating_mul(1000)))
            .maybe("srv_own", r.own.map(pos))
            .maybe("srv_target", r.target.map(pos))
            .maybe("srv_dist", dist)
            .maybe(
                "cooldown_left",
                r.cooldown_left_ms.map(|v| ms(u64::from(v) * 1000)),
            )
    }
}

fn gap_of(from: Option<u64>, to: Option<u64>) -> Option<u64> {
    to?.checked_sub(from?)
}
