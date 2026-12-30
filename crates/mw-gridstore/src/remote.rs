//! 远程输电站成对结算规则。
use crate::Units;
/// 单对远程输电站的最大净输送容量（单位/秒）。
pub const REMOTE_CAP: Units = 10000;
/// 每座远程输电站的固定维持功耗（单位/秒）。
pub const REMOTE_UPKEEP: Units = 200;

/// 远程输电站成对结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoteSettle {
    /// 实际送达接收端的功率（不含维持功耗）。
    pub delivered: Units,
    /// 发送端总耗电（含自身维持功耗）。
    pub a_draw: Units,
    /// 接收端固定维持功耗。
    pub b_upkeep: Units,
    /// 接收端缺口功率（含维持功耗）。
    pub b_deficit: Units,
    /// 若受链路容量限制仍有未满足需求，记录等待原因。
    pub waiting: Option<RemoteWait>,
}
/// 远程输电等待原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteWait {
    /// 链路已满载，无法满足额外需求。
    LinkFull,
}

/// Both paired terminals owe their fixed upkeep even when no load fits.
/// The sender's reservation reduces its transferable surplus first.
pub fn remote_settle(a_surplus: Units, b_demand: Units) -> RemoteSettle {
    let delivered = a_surplus
        .saturating_sub(REMOTE_UPKEEP)
        .min(b_demand)
        .min(REMOTE_CAP);
    RemoteSettle {
        delivered,
        a_draw: delivered + REMOTE_UPKEEP,
        b_upkeep: REMOTE_UPKEEP,
        b_deficit: (b_demand - delivered).saturating_add(REMOTE_UPKEEP),
        waiting: (delivered == REMOTE_CAP && b_demand > REMOTE_CAP).then_some(RemoteWait::LinkFull),
    }
}
