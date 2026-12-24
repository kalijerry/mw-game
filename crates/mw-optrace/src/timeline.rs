//! 把操作事件写成 `mw-diag/1` 的 `== ops ==` 分节和摘要结论。

use crate::server_text::ServerView;
use crate::text::{meters, ms, pos, secs, utc, Header, Line, Report};
use crate::{round_trip, summarize, Action, Capture, Event, OpSummary, Outcome, Reject};
use std::collections::BTreeMap;

/// 拒绝规则名，[`Reject::rule`] 是这里的下标。
pub const RULES: [&str; 22] = [
    "unknown",
    "out_of_reach",
    "cooldown",
    "target_gone",
    "invulnerable",
    "no_access",
    "stale",
    "no_sight",
    "wrong_tool",
    "no_space",
    "missing",
    "occupied",
    "target_occupied",
    "same_block",
    "not_placeable",
    "needs_water",
    "bad_facing",
    "locked",
    "no_room",
    "not_loaded",
    "too_fast",
    "blocked",
];

/// 操作种类在文本里的名字。
pub fn action_name(action: Action) -> &'static str {
    match action {
        Action::Other => "other",
        Action::Attack => "attack",
        Action::Shoot => "shoot",
        Action::Break => "break",
        Action::Place => "place",
        Action::Use => "use",
        Action::Inventory => "inventory",
        Action::Move => "move",
    }
}

fn result_name(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::None => "pending",
        Outcome::Applied => "applied",
        Outcome::NotExecuted => "refused",
        Outcome::NotSent => "not_sent",
        Outcome::Unknown => "unknown",
        Outcome::Superseded => "superseded",
    }
}

/// 要看哪一部分。
#[derive(Clone, Debug, Default)]
pub struct Query {
    /// 从这一刻起（微秒）。
    pub from_us: Option<u64>,
    /// 到这一刻止（微秒）。
    pub to_us: Option<u64>,
    /// `键=值` 筛选，键是记录行里的键，如 `cmd=attack`、`result=refused`。
    pub filters: Vec<(String, String)>,
}

fn reject_fields(line: Line, reject: Option<Reject>) -> Line {
    let Some(r) = reject else {
        return line;
    };
    let rule = RULES.get(usize::from(r.rule)).copied().unwrap_or("unknown");
    let amount = |v: f64| match rule {
        "out_of_reach" | "no_sight" | "too_fast" | "blocked" => meters(v / 1000.),
        "cooldown" | "invulnerable" => ms((v.max(0.) * 1000.) as u64),
        _ => format!("{v}"),
    };
    line.field("rule", rule)
        .field("actual", amount(r.actual))
        .field("limit", amount(r.limit))
}

fn op_line(o: &OpSummary, ev: u64, see: Option<u64>, server: &ServerView) -> Line {
    let gap = |from: Option<u64>, to: Option<u64>| Some(ms(to?.checked_sub(from?)?));
    let start = o.press.or(o.queued).or(o.sent).or(o.reply).or(o.delivered);
    let dist = o.own.zip(o.target).map(|(a, b)| {
        let square: f64 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
        meters(square.sqrt())
    });
    let line = Line::new("op")
        .field("ev", ev)
        .maybe("t", start.map(secs))
        .field("pred", o.trace)
        .maybe("op", (o.op != 0).then_some(o.op))
        .field("cmd", action_name(o.action))
        .field("result", result_name(o.outcome))
        .maybe("queue", gap(o.press.or(o.queued), o.sent))
        .maybe("rtt", gap(o.sent, o.reply))
        .maybe("to_main", gap(o.reply, o.delivered))
        .maybe("to_screen", gap(o.delivered, o.effect))
        .maybe("retries", (o.retries > 0).then_some(o.retries))
        .maybe("rolled_back", o.rollback.map(secs))
        .maybe("own", o.own.map(pos))
        .maybe("target", o.target.map(pos))
        .maybe("feet_dist", dist);
    let line = server.annotate(line, o);
    let reject = o.reject.or_else(|| server.reject(o));
    let line = reject_fields(line, reject).maybe("see", see.map(|e| format!("ev:{e}")));
    if failed(o) {
        line.important()
    } else {
        line
    }
}

fn failed(o: &OpSummary) -> bool {
    !matches!(
        o.outcome,
        Outcome::None | Outcome::Applied | Outcome::Superseded
    )
}

/// 照 `query` 写一份操作报告。文件头里除起点和时长外由调用方给。
pub fn report(capture: &Capture, mut header: Header, query: &Query) -> Report {
    let events = &capture.events;
    header.start_utc = utc(capture.start_unix_ms);
    header.span_us = events.iter().map(|e| e.t_us).max().unwrap_or(0);
    let mut out = Report::new(header);
    let ops = summarize(events);
    let server = ServerView::new(&ops, &capture.server);
    // 每次操作的首个事件和给出结论的事件。
    let mut marks: BTreeMap<u64, (u64, Option<u64>)> = BTreeMap::new();
    for Event {
        ev, trace, outcome, ..
    } in events
    {
        let mark = marks.entry(*trace).or_insert((*ev, None));
        if *outcome != Outcome::None {
            mark.1.get_or_insert(*ev);
        }
    }
    let inside = |o: &OpSummary| {
        let at = o.press.or(o.queued).or(o.sent).or(o.reply).unwrap_or(0);
        query.from_us.is_none_or(|from| at >= from) && query.to_us.is_none_or(|to| at <= to)
    };
    let mut found: BTreeMap<(&str, &str, &str), (u64, u64)> = BTreeMap::new();
    let mut totals: BTreeMap<&str, u64> = BTreeMap::new();
    let mut kept = Vec::new();
    // 没发出去就被后一次顶掉的操作：不算被拒，但玩家那一下同样没有效果。
    let mut dropped: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    for o in ops.iter().filter(|o| inside(o)) {
        let (ev, see) = marks.get(&o.trace).copied().unwrap_or_default();
        let line = op_line(o, ev, see, &server);
        if query.filters.iter().any(|(k, v)| line.get(k) != Some(v)) {
            continue;
        }
        *totals.entry(action_name(o.action)).or_default() += 1;
        if failed(o) {
            let rule = o
                .reject
                .or_else(|| server.reject(o))
                .and_then(|r| RULES.get(usize::from(r.rule)));
            let key = (
                action_name(o.action),
                result_name(o.outcome),
                rule.copied().unwrap_or("unknown"),
            );
            let entry = found.entry(key).or_insert((0, see.unwrap_or(ev)));
            entry.0 += 1;
        }
        if o.outcome == Outcome::Superseded {
            let entry = dropped.entry(action_name(o.action)).or_insert((0, ev));
            entry.0 += 1;
        }
        kept.push(*o);
        out.push("ops", line);
    }
    let mut found: Vec<_> = found.into_iter().collect();
    found.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    for ((cmd, result, rule), (count, see)) in found {
        out.summary(
            Line::new("finding")
                .field("severity", "high")
                .field("code", format!("{cmd}_{result}"))
                .field("count", count)
                .field("total", totals.get(cmd).copied().unwrap_or(count))
                .field("rule", rule)
                .field("basis", "measured")
                .field("see", format!("ev:{see}")),
        );
    }
    for (cmd, (count, see)) in dropped {
        out.summary(
            Line::new("finding")
                .field("severity", "high")
                .field("code", format!("{cmd}_never_sent"))
                .field("count", count)
                .field("total", totals.get(cmd).copied().unwrap_or(count))
                .field("rule", "replaced_while_waiting")
                .field("basis", "measured")
                .field("see", format!("ev:{see}")),
        );
    }
    out.summary(if kept.is_empty() {
        Line::no_data("stat", "no operations recorded in range")
    } else {
        Line::new("stat")
            .field("ops", kept.len())
            .maybe("rtt_p50", round_trip(&kept).map(ms))
            .field("basis", "measured")
    });
    out
}
