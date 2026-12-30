//! 联机操作记录整理成调试器页面要的样子：一行一次操作，带分段耗时、两端位置和失败原因。

use mw_optrace::{
    breakdown, server_offset, summarize, Action, Capture, OpSummary, Outcome, Reject, ServerOp,
    RULES,
};

/// 列表里的一行。
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// 客户端一侧的归并结果。
    pub client: OpSummary,
    /// 服务端记录，没取到是 `None`。
    pub server: Option<ServerOp>,
    /// 各段微秒数，下标同 [`mw_optrace::STEPS`]。
    pub steps: [Option<u64>; 7],
}

impl Row {
    /// 按键（或排队、发出）到最后一步的微秒数，未知时返回零。
    pub fn total_us(&self) -> u64 {
        self.measured_total_us().unwrap_or(0)
    }

    /// 记录里同时有起点和结束事件时，返回两者之间的微秒数。
    pub fn measured_total_us(&self) -> Option<u64> {
        let c = &self.client;
        let start = c.press.or(c.queued).or(c.sent)?;
        let ends = [c.effect, c.delivered, c.reply, c.rollback];
        let end = ends.into_iter().flatten().max()?;
        end.checked_sub(start)
    }

    /// 服务端没执行，或不知道执行没有。
    pub fn failed(&self) -> bool {
        !matches!(
            self.client.outcome,
            Outcome::None | Outcome::Applied | Outcome::Superseded
        )
    }

    /// 拒绝原因：客户端拿到的优先，没有就用服务端记的。
    pub fn reject(&self) -> Option<Reject> {
        self.client.reject.or(self.server.and_then(|s| s.reject))
    }

    /// 给人看的结论，失败时带原因和数值。
    pub fn verdict(&self) -> String {
        let word = match self.client.outcome {
            Outcome::None => "还没有结论",
            Outcome::Applied => "成功",
            Outcome::NotExecuted if self.client.action == Action::Move => "被服务端拉回",
            Outcome::NotExecuted => "被拒",
            Outcome::NotSent => "没发出去",
            Outcome::Unknown => "不知道执行没有",
            Outcome::Superseded => "被后一次顶掉",
        };
        match self.reject() {
            Some(r) if self.failed() => {
                format!("{word}：{}", reason_for_action(&r, self.client.action))
            }
            None if self.client.outcome == Outcome::NotExecuted => {
                format!("{word}：记录里没有拒绝原因")
            }
            _ => word.to_owned(),
        }
    }
}

/// 命令拒绝原因的中文说明。距离按毫米、时间按毫秒记录。
pub fn reason(r: &Reject) -> String {
    reason_for_action(r, Action::Other)
}

fn reason_for_action(r: &Reject, action: Action) -> String {
    let meters = |v: f64| v / 1000.;
    match RULES.get(usize::from(r.rule)).copied() {
        Some("out_of_reach") if r.limit > 0. => format!(
            "够不着，距离 {:.2} 格，上限 {:.2} 格",
            meters(r.actual),
            meters(r.limit)
        ),
        Some("out_of_reach") => "够不着".to_owned(),
        Some("cooldown") if r.limit > 0. => format!(
            "还在冷却，隔了 {:.0} 毫秒，要 {:.0} 毫秒",
            r.actual, r.limit
        ),
        Some("cooldown") => "还在冷却".to_owned(),
        // 移动回拉的 too_fast 与命令拒绝的 Told 共用编号。
        Some("too_fast") if action == Action::Move => format!(
            "移动过快，移动 {:.2} 格，上限 {:.2} 格",
            meters(r.actual),
            meters(r.limit)
        ),
        Some("too_fast") => "原因见聊天消息".to_owned(),
        Some("blocked") if action == Action::Move => {
            format!("移动被挡住，尝试移动 {:.2} 格", meters(r.actual))
        }
        Some("blocked") => "原因未归类".to_owned(),
        Some("target_gone") => "目标已经不在".to_owned(),
        Some("invulnerable") => "目标无敌中".to_owned(),
        Some("no_access") => "没有权限".to_owned(),
        Some("stale") => "客户端看到的状态过期了".to_owned(),
        Some("no_sight") => "视线被挡住".to_owned(),
        Some("wrong_tool") => "工具不对".to_owned(),
        Some("no_space") => "放不下".to_owned(),
        Some("missing") => "要操作的东西不存在".to_owned(),
        Some("occupied") => "里面还有东西".to_owned(),
        Some(other) if other != "unknown" => {
            format!("{other}，实际 {}，上限 {}", r.actual, r.limit)
        }
        _ => "原因未归类".to_owned(),
    }
}

/// 列表的筛选条件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// 只看这一种。
    pub action: Option<Action>,
    /// 只看失败。
    pub failed: bool,
    /// 总耗时不小于这么多毫秒。
    pub min_ms: u64,
}

impl Filter {
    /// 这一行要不要显示。
    pub fn keeps(&self, row: &Row) -> bool {
        self.action.is_none_or(|a| a == row.client.action)
            && (!self.failed || row.failed())
            && row.total_us() / 1000 >= self.min_ms
    }
}

/// 按第一次出现的顺序整理全部操作。
pub fn rows(capture: &Capture) -> Vec<Row> {
    let ops = summarize(&capture.events);
    let offset = server_offset(&ops, &capture.server);
    ops.into_iter()
        .map(|client| {
            let server = capture.server.iter();
            let server = server
                .filter(|_| client.op != 0)
                .find(|s| s.op == client.op)
                .copied();
            Row {
                steps: breakdown(&client, server.as_ref(), offset),
                client,
                server,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_optrace::{Event, Kind};

    #[test]
    fn a_missed_swing_reads_as_refused_with_distances() {
        let mut sent = Event::new(Kind::Sent, 1, Action::Attack);
        (sent.t_us, sent.op) = (10, 4);
        let mut reply = Event::new(Kind::Reply, 1, Action::Attack);
        (reply.t_us, reply.op, reply.outcome) = (400_010, 4, Outcome::NotExecuted);
        reply.reject = Some(Reject {
            rule: 1,
            actual: 6_200.,
            limit: 5_500.,
            object: 3,
        });
        let capture = Capture {
            start_unix_ms: 0,
            events: vec![sent, reply],
            server: Vec::new(),
        };
        let all = rows(&capture);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].verdict(), "被拒：够不着，距离 6.20 格，上限 5.50 格");
        assert_eq!(all[0].total_us(), 400_000);
        assert!(Filter {
            failed: true,
            min_ms: 400,
            ..Filter::default()
        }
        .keeps(&all[0]));
        assert!(!Filter {
            min_ms: 401,
            ..Filter::default()
        }
        .keeps(&all[0]));
    }
}
