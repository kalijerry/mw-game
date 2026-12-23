//! 版本化的文件编码，全部小端。
//!
//! 头 24 字节：`MWOP`、版本 `u16`、每条字节数 `u16`、条数 `u32`、保留 `u32`、
//! 时间起点的 Unix 毫秒 `u64`。
//! 读的一方按头里的每条字节数跳，以后在末尾加字段不影响旧读法。
//!
//! | 偏移 | 类型 | 字段 |
//! | --- | --- | --- |
//! | 0 | u64 | `t_us` |
//! | 8 | u64 | `trace` |
//! | 16 | u64 | `op` |
//! | 24 | u64 | `server_us` |
//! | 32 | u8 | `kind` |
//! | 33 | u8 | `action` |
//! | 34 | u8 | `outcome` |
//! | 35 | u8 | `attempt` |
//! | 36 | u8 | 标志：1 有 `own`，2 有 `target`，4 有 `reject` |
//! | 37 | 3×f64 | `own` |
//! | 61 | 3×f64 | `target` |
//! | 85 | u16 | 拒绝规则编号 |
//! | 87 | f64 | 实际值 |
//! | 95 | f64 | 上限 |
//! | 103 | u64 | 对象编号 |
//! | 111 | u64 | `ev` |

use crate::{Action, Event, Kind, Outcome, Reject};

/// 当前版本。
pub const VERSION: u16 = 1;
/// 当前版本每条事件的字节数。
pub const RECORD_BYTES: usize = 119;
const MAGIC: &[u8; 4] = b"MWOP";
const HEADER: usize = 24;

/// 一份读出来的文件。
#[derive(Clone, Debug, PartialEq)]
pub struct Capture {
    /// `t_us` 起点的 Unix 毫秒时刻。
    pub start_unix_ms: u64,
    /// 按记录顺序。
    pub events: Vec<Event>,
}

/// 文件读不出来的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// 不是操作追踪文件。
    Magic,
    /// 版本不认识。
    Version(u16),
    /// 长度对不上。
    Truncated,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Magic => f.write_str("not an operation trace"),
            Self::Version(v) => write!(f, "unsupported operation trace version {v}"),
            Self::Truncated => f.write_str("truncated operation trace"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// 编成一份文件内容。
pub fn encode(start_unix_ms: u64, events: &[Event]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + events.len() * RECORD_BYTES);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(RECORD_BYTES as u16).to_le_bytes());
    out.extend_from_slice(&(events.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&start_unix_ms.to_le_bytes());
    for e in events {
        for v in [e.t_us, e.trace, e.op, e.server_us] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let flags = u8::from(e.own.is_some())
            | u8::from(e.target.is_some()) << 1
            | u8::from(e.reject.is_some()) << 2;
        out.extend_from_slice(&[
            e.kind as u8,
            e.action as u8,
            e.outcome as u8,
            e.attempt,
            flags,
        ]);
        for point in [e.own, e.target] {
            for v in point.unwrap_or_default() {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        let r = e.reject.unwrap_or(Reject {
            rule: 0,
            actual: 0.,
            limit: 0.,
            object: 0,
        });
        out.extend_from_slice(&r.rule.to_le_bytes());
        out.extend_from_slice(&r.actual.to_le_bytes());
        out.extend_from_slice(&r.limit.to_le_bytes());
        out.extend_from_slice(&r.object.to_le_bytes());
        out.extend_from_slice(&e.ev.to_le_bytes());
    }
    out
}

fn take<const N: usize>(record: &[u8], at: usize) -> [u8; N] {
    let mut out = [0; N];
    out.copy_from_slice(&record[at..at + N]);
    out
}

/// 读回事件。认不出步骤的条目跳过。
pub fn decode(bytes: &[u8]) -> Result<Capture, DecodeError> {
    if bytes.len() < HEADER || &bytes[..4] != MAGIC {
        return Err(DecodeError::Magic);
    }
    let version = u16::from_le_bytes(take(bytes, 4));
    if version != VERSION {
        return Err(DecodeError::Version(version));
    }
    let size = usize::from(u16::from_le_bytes(take(bytes, 6)));
    let count = u32::from_le_bytes(take(bytes, 8)) as usize;
    let body = &bytes[HEADER..];
    if size < RECORD_BYTES || count.checked_mul(size) != Some(body.len()) {
        return Err(DecodeError::Truncated);
    }
    let events = body.chunks_exact(size).filter_map(|r| {
        let u = |at| u64::from_le_bytes(take(r, at));
        let f = |at| f64::from_le_bytes(take(r, at));
        let point = |at| [f(at), f(at + 8), f(at + 16)];
        let flags = r[36];
        Some(Event {
            ev: u(111),
            t_us: u(0),
            trace: u(8),
            op: u(16),
            server_us: u(24),
            kind: Kind::from_code(r[32])?,
            action: Action::from_code(r[33]),
            outcome: Outcome::from_code(r[34]),
            attempt: r[35],
            own: (flags & 1 != 0).then(|| point(37)),
            target: (flags & 2 != 0).then(|| point(61)),
            reject: (flags & 4 != 0).then(|| Reject {
                rule: u16::from_le_bytes(take(r, 85)),
                actual: f(87),
                limit: f(95),
                object: u(103),
            }),
        })
    });
    Ok(Capture {
        start_unix_ms: u64::from_le_bytes(take(bytes, 16)),
        events: events.collect(),
    })
}
