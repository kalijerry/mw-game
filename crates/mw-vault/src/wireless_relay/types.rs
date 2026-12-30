//! 无线中继锚点、错误原因与单次传输结算结果定义。

use std::collections::BTreeSet;

use mw_world::ChunkPos;

use crate::access::PlayerId;
use crate::wireless::Area;
use crate::wireless_config::{RelayChannel, RelayMedium, RelayRole, RelayTier};
use crate::Cell;

/// 单个无线中继锚点（发射端或接收端）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayAnchor {
    /// 锚点编号。
    pub id: u32,
    /// 所属配对频道（按网络与频道号隔离）。
    pub channel: RelayChannel,
    /// 传输介质类型。
    pub medium: RelayMedium,
    /// 锚点角色（发射端或接收端）。
    pub role: RelayRole,
    /// 锚点档位。
    pub tier: RelayTier,
    /// 锚点所在区域编号。
    pub area: Area,
    /// 锚点所在格坐标。
    pub at: Cell,
    /// 是否在线。
    pub online: bool,
    /// 本地权威能量缓冲，用于支付每窗口待机能耗与物料/流体传输能耗。
    pub energy_buffer: u64,
    /// 允许操作该锚点的玩家集合；调用方须在集合内方可发起中继传输。
    pub authorized: BTreeSet<PlayerId>,
}

/// 无线中继校验或执行失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayError {
    /// 锚点编号已存在。
    DuplicateAnchor(u32),
    /// 指定的锚点编号不存在。
    UnknownAnchor(u32),
    /// 收发端频道或介质不匹配。
    ChannelMismatch,
    /// 收发端角色相同或方向相反。
    SameRole,
    /// 操作者未获收发双端授权。
    Unauthorized,
    /// 发射端或接收端处于离线状态。
    Offline,
    /// 跨维传输所需档位未解锁。
    CrossDimLocked,
    /// 跨维锚点所在区块未常驻加载。
    AnchorUnloaded {
        /// 未加载锚点所在区域。
        area: Area,
        /// 未加载区块坐标。
        chunk: ChunkPos,
    },
    /// 跨维损耗达到或超过 100%，不可中继。
    FullLoss,
    /// 锚点能量缓冲不足。
    NoPower {
        /// 本次需要消耗的能量。
        need: u64,
        /// 当前可用能量缓冲。
        have: u64,
    },
    /// 当前窗口带宽额度已用尽。
    BandwidthExhausted {
        /// 剩余可用带宽额度。
        available: u64,
    },
    /// 请求传输量为零。
    ZeroAmount,
}

/// 单次无线中继结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayTransfer {
    /// 实际发出的数量。
    pub sent: u64,
    /// 对端实际收到的数量（扣除跨维电力损耗后）。
    pub received: u64,
    /// 跨维传输损耗量。
    pub loss: u64,
    /// 本次双端合计消耗的能量缓冲。
    pub energy_spent: u64,
    /// 生效的跨维损耗万分比。
    pub loss_bps: u32,
    /// 结算所属的 1,000 毫秒窗口序号。
    pub window: u64,
}
