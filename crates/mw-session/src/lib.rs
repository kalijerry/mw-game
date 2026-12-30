//! 联机会话的内存协议规则。
//!
//! In-memory protocol rules. The host owns authentication, time and durable transactions.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod client;
mod codec;
mod ledger;
mod ops;
mod rate;
mod server;
mod versions;
mod window;

pub use client::*;
pub use ledger::{LedgerConfig, Payload, Receipt, ReceiptLedger, ReceiptStats};
pub use ops::*;
pub use rate::{PlayerRateLimiter, RateConfig, RateKind};
pub use server::*;
pub use versions::*;

/// 玩家稳定标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerId(pub u64);
/// 玩家作用域内的操作编号；`0` 用作空上界，接纳时无效（有效操作从 `1` 起）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OpId(pub u64);
/// 请求载荷摘要，用于幂等比对。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest(pub u64);

/// FNV-1a for comparing requests. The authenticated caller must recompute it.
pub fn digest(bytes: &[u8]) -> Digest {
    Digest(bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    }))
}

/// 会话状态机与编解码错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    /// 恢复令牌与会话记录不匹配。
    BadToken,
    /// 会话已关闭或挂起超时，不能继续恢复。
    Expired,
    /// 会话已处于活跃状态（或登录认证时仍处于挂起状态）。
    AlreadyActive,
    /// 目标操作不在该玩家的在途集合中。
    NotInFlight,
    /// 服务端没有该玩家的会话记录。
    UnknownPlayer,
    /// 序列化字节校验失败，附带静态错误原因。
    BadBytes(&'static str),
    /// 会话尚未通过安全校验。
    NotSecure,
    /// 发件箱已暂停，暂不接受新操作。
    Paused,
    /// 操作序号已达上限，无法继续分配。
    Exhausted,
    /// 恢复时间戳早于会话挂起时刻。
    TimeReversed,
}
