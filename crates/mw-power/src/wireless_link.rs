//! 无线输电链路的频道隔离、常驻区块与能耗损耗纯规则。
//!
//! 供与 [`crate::LinkKind::Remote`] 协作的无线发/收端使用，全程整数运算，
//! 不读取墙钟时间，也不依赖世界或图形模块。

use crate::types::Power;

/// 万分比基准（10,000 = 100%）。
pub const WIRELESS_BPS_SCALE: u32 = 10_000;

/// 单条无线输电配对链路的权威策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WirelessLinkPolicy {
    /// 配对频道编号，发射端与接收端须严格一致。
    pub channel: u32,
    /// 单窗口最大发射功率上限。
    pub capacity: Power,
    /// 跨维度或远距传输损耗万分比（`0..10_000`）。
    pub loss_bps: u32,
    /// 启动该链路必须先由发射端支付的待机功率。
    pub standby_power: Power,
    /// 跨维度使用时是否要求远端锚点区块已常驻加载。
    pub require_loaded: bool,
}

/// 无线输电报价被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WirelessReject {
    /// 发射端与接收端频道不匹配。
    ChannelMismatch,
    /// 远端锚点所在区块未常驻加载。
    Unloaded,
    /// 损耗达到或超过 100%，不允许建立有效链路。
    FullLoss,
    /// 可用功率不足以覆盖待机功率。
    NoPower,
    /// 可用容量为 0。
    NoBandwidth,
}

/// 一次无线输电请求的确定性结算报价。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WirelessPowerQuote {
    /// 从发射端扣减的待机功率。
    pub standby: Power,
    /// 实际进入信道的有效发射功率（已扣除待机且不超过容量）。
    pub sent: Power,
    /// 经损耗后到达接收端的功率（严格满足 `delivered + loss == sent`）。
    pub delivered: Power,
    /// 传输过程中的功率损耗。
    pub loss: Power,
    /// 若被拒绝，给出权威拒绝原因；此时其余数值均为 0。
    pub rejected: Option<WirelessReject>,
}

impl WirelessPowerQuote {
    fn reject(reason: WirelessReject) -> Self {
        Self {
            standby: 0,
            sent: 0,
            delivered: 0,
            loss: 0,
            rejected: Some(reason),
        }
    }
}

/// 按频道、常驻状态、待机功率、带宽上限与整数万分比损耗计算一次无线输电结果。
pub fn quote_transfer(
    policy: &WirelessLinkPolicy,
    rx_channel: u32,
    available_power: Power,
    demand: Power,
    remote_loaded: bool,
) -> WirelessPowerQuote {
    if policy.channel != rx_channel {
        return WirelessPowerQuote::reject(WirelessReject::ChannelMismatch);
    }
    if policy.require_loaded && !remote_loaded {
        return WirelessPowerQuote::reject(WirelessReject::Unloaded);
    }
    if policy.loss_bps >= WIRELESS_BPS_SCALE {
        return WirelessPowerQuote::reject(WirelessReject::FullLoss);
    }
    if available_power < policy.standby_power {
        return WirelessPowerQuote::reject(WirelessReject::NoPower);
    }
    if policy.capacity == 0 {
        return WirelessPowerQuote::reject(WirelessReject::NoBandwidth);
    }
    let after_standby = available_power - policy.standby_power;
    let sent = after_standby.min(demand).min(policy.capacity);
    if sent == 0 {
        return WirelessPowerQuote::reject(WirelessReject::NoPower);
    }
    let keep = u128::from(WIRELESS_BPS_SCALE.saturating_sub(policy.loss_bps));
    let delivered = ((u128::from(sent) * keep) / u128::from(WIRELESS_BPS_SCALE)) as Power;
    WirelessPowerQuote {
        standby: policy.standby_power,
        sent,
        delivered,
        loss: sent - delivered,
        rejected: None,
    }
}
