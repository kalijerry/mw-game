//! 服务端那一侧的记录：每次操作一条，带收到、开始判定、判定完的时刻和当时用到的位置。
//!
//! 时刻用服务端自己的运行时钟（微秒），和客户端事件不是同一个起点；
//! [`server_offset`] 用同一批操作的来回时间估出两端的差。编码见 [`encode_server`]。

use crate::{clock_offset, Action, ClockSample, DecodeError, OpSummary, Outcome, Reject};

/// 一条编码后的字节数。
pub const SERVER_RECORD_BYTES: usize = 121;

/// 服务端记下的一次操作。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ServerOp {
    /// 线上操作号，和客户端事件的 `op` 对应。
    pub op: u64,
    /// 网络线程收到请求。
    pub received_us: u64,
    /// 模拟线程开始判定，没轮到是 0。
    pub started_us: u64,
    /// 判定完成，没判完是 0。
    pub ended_us: u64,
    /// 判定时的游戏时间（毫秒）。
    pub game_ms: u64,
    /// 哪种操作。
    pub action: Action,
    /// 结论。
    pub outcome: Outcome,
    /// 判定前离下次能出手还差多少毫秒，这类操作没有冷却就是 `None`。
    pub cooldown_left_ms: Option<u32>,
    /// 判定时服务端认定的玩家脚底位置。
    pub own: Option<[f64; 3]>,
    /// 判定时服务端认定的目标位置。
    pub target: Option<[f64; 3]>,
    /// 拒绝原因。
    pub reject: Option<Reject>,
}

/// 依次编码，全部小端，每条 [`SERVER_RECORD_BYTES`] 字节。
pub fn encode_server(records: &[ServerOp]) -> Vec<u8> {
    let mut out = Vec::with_capacity(records.len() * SERVER_RECORD_BYTES);
    for r in records {
        let end = out.len() + SERVER_RECORD_BYTES;
        for v in [r.op, r.received_us, r.started_us, r.ended_us, r.game_ms] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let flags = u8::from(r.own.is_some())
            | u8::from(r.target.is_some()) << 1
            | u8::from(r.reject.is_some()) << 2
            | u8::from(r.cooldown_left_ms.is_some()) << 3;
        out.extend_from_slice(&[r.action as u8, r.outcome as u8, flags]);
        out.extend_from_slice(&r.cooldown_left_ms.unwrap_or(0).to_le_bytes());
        for point in [r.own, r.target] {
            for v in point.unwrap_or_default() {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        if let Some(j) = r.reject {
            out.extend_from_slice(&j.rule.to_le_bytes());
            out.extend_from_slice(&j.actual.to_le_bytes());
            out.extend_from_slice(&j.limit.to_le_bytes());
            out.extend_from_slice(&j.object.to_le_bytes());
        }
        out.resize(end, 0);
    }
    out
}

/// 读回 [`encode_server`] 的结果，长度不是整条数时报错。
pub fn decode_server(bytes: &[u8]) -> Result<Vec<ServerOp>, DecodeError> {
    if bytes.len() % SERVER_RECORD_BYTES != 0 {
        return Err(DecodeError::Truncated);
    }
    let records = bytes.chunks_exact(SERVER_RECORD_BYTES).map(|r| {
        let take = |at: usize| {
            let mut v = [0u8; 8];
            v.copy_from_slice(&r[at..at + 8]);
            v
        };
        let u = |at| u64::from_le_bytes(take(at));
        let f = |at| f64::from_le_bytes(take(at));
        let point = |at| [f(at), f(at + 8), f(at + 16)];
        let flags = r[42];
        ServerOp {
            op: u(0),
            received_us: u(8),
            started_us: u(16),
            ended_us: u(24),
            game_ms: u(32),
            action: Action::from_code(r[40]),
            outcome: Outcome::from_code(r[41]),
            cooldown_left_ms: (flags & 8 != 0)
                .then(|| u32::from_le_bytes([r[43], r[44], r[45], r[46]])),
            own: (flags & 1 != 0).then(|| point(47)),
            target: (flags & 2 != 0).then(|| point(71)),
            reject: (flags & 4 != 0).then(|| Reject {
                rule: u16::from_le_bytes([r[95], r[96]]),
                actual: f(97),
                limit: f(105),
                object: u(113),
            }),
        }
    });
    Ok(records.collect())
}

/// 服务端时钟减客户端记录时钟（微秒），取来回最短、且没重发过的那次操作来估。
pub fn server_offset(ops: &[OpSummary], records: &[ServerOp]) -> Option<i64> {
    let samples: Vec<_> = ops
        .iter()
        .filter(|o| o.op != 0 && o.retries == 0)
        .filter_map(|o| {
            let r = records.iter().find(|r| r.op == o.op && r.ended_us != 0)?;
            Some(ClockSample {
                sent_us: o.sent?,
                server_us: r.received_us / 2 + r.ended_us / 2,
                reply_us: o.reply?,
            })
        })
        .collect();
    clock_offset(&samples)
}
