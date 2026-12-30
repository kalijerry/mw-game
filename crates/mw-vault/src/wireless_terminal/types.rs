//! 便携无线终端的值类型：错误原因、环境上下文与链路授权结果。

use crate::access::{Acl, PlayerId};
use crate::engine::SubmitError;
use crate::federation::NetId;
use crate::media::Refusal;
use crate::wireless::{AccessPoint, Area, CrossDimRelay};
use crate::wireless_config::{ChunkResidency, WirelessRules};
use crate::Cell;

/// 便携无线终端操作失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalError {
    Unbound,
    CoreOffline,
    Permission,
    CrossDimLocked,
    OutOfRange,
    CoreUnloaded,
    Battery,
    Mismatch,
    Refused(Refusal),
    Short { have: u64 },
    Order(SubmitError),
}

/// 一次便携无线终端操作的环境上下文。
pub struct TerminalCtx<'a> {
    pub holder: PlayerId,
    pub area: Area,
    pub pos: Cell,
    pub acl: &'a Acl,
    pub points: &'a [AccessPoint],
    pub relays: &'a [CrossDimRelay],
    pub residency: &'a dyn ChunkResidency,
    pub rules: WirelessRules,
}

/// 通过接入校验后的链路元数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkAccess {
    pub net: NetId,
    pub cross_dim: bool,
    pub via_relay: bool,
    pub loss_bps: u32,
    pub op_cost: u32,
}
