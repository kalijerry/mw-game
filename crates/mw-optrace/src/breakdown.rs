//! 把一次操作拆成首尾相接的几段耗时。调试器页面和文本共用。

use crate::{OpSummary, ServerOp};

/// 按时间顺序的分段名。
pub const STEPS: [&str; 7] = [
    "client_queue",
    "net_up",
    "server_queue",
    "server_run",
    "net_down",
    "to_main",
    "to_screen",
];

/// 各段微秒数，下标同 [`STEPS`]；缺时刻的段是 `None`。`offset` 来自 [`crate::server_offset`]，
/// 没有服务端记录时上下行与服务端两段都缺。
pub fn breakdown(
    o: &OpSummary,
    server: Option<&ServerOp>,
    offset: Option<i64>,
) -> [Option<u64>; 7] {
    let gap = |from: Option<u64>, to: Option<u64>| to?.checked_sub(from?);
    let at = |pick: fn(&ServerOp) -> u64| server.map(pick).filter(|&v| v != 0);
    // 服务端时刻换到客户端记录时钟上。
    let local = |v: Option<u64>| v?.checked_add_signed(-offset?);
    let (received, started, ended) = (
        at(|r| r.received_us),
        at(|r| r.started_us),
        at(|r| r.ended_us),
    );
    [
        gap(o.press.or(o.queued), o.sent),
        gap(o.sent, local(received)),
        gap(received, started),
        gap(started, ended),
        gap(local(ended), o.reply),
        gap(o.reply, o.delivered),
        gap(o.delivered, o.effect),
    ]
}
