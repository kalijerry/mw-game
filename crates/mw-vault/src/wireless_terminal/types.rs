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
    /// 终端尚未绑定主库网核心。
    Unbound,
    /// 主库网核心所在位置没有在线接入点覆盖。
    CoreOffline,
    /// 权限不足。
    Permission,
    /// 当前档位未解锁跨维度访问。
    CrossDimLocked,
    /// 同维度下超出当前档位或接入点覆盖半径。
    OutOfRange,
    /// 跨维访问时主库网核心所在区块未常驻加载。
    CoreUnloaded,
    /// 电量不足以完成本次操作。
    Battery,
    /// 同一操作编号携带了不同的参数指纹。
    Mismatch,
    /// 库网拒绝存入。
    Refused(Refusal),
    /// 库网中可取数量不足。
    Short {
        /// 网络中当前可见数量。
        have: u64,
    },
    /// 向制作引擎提交订单失败。
    Order(SubmitError),
}

/// 一次便携无线终端操作的环境上下文。
pub struct TerminalCtx<'a> {
    /// 当前持有终端的操作者编号。
    pub holder: PlayerId,
    /// 操作者所在区域编号。
    pub area: Area,
    /// 操作者所在方块格坐标。
    pub pos: Cell,
    /// 主库网权限表。
    pub acl: &'a Acl,
    /// 场景内全部接入点列表。
    pub points: &'a [AccessPoint],
    /// 场景内全部跨维中继列表。
    pub relays: &'a [CrossDimRelay],
    /// 区块常驻状态查询接口。
    pub residency: &'a dyn ChunkResidency,
    /// 当前生效的无线系统规则。
    pub rules: WirelessRules,
}

/// 通过接入校验后的链路元数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkAccess {
    /// 目标库网编号。
    pub net: NetId,
    /// 本次访问是否跨维度。
    pub cross_dim: bool,
    /// 本次跨维访问是否经由专属双向中继降低损耗。
    pub via_relay: bool,
    /// 生效的跨维附加能耗万分比。
    pub loss_bps: u32,
    /// 本次操作需要扣除的电量。
    pub op_cost: u32,
}
