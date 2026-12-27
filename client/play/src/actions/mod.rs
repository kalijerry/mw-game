//! 单机动作的残留类型与铭刻运行期状态。联机局的动作由服务端裁决，本机只发送请求。

pub(crate) mod chain;
pub(crate) mod enchant;
pub(crate) mod enchant_break;
pub(crate) mod enchant_break_plan;
pub(crate) mod enchant_runtime;

pub use mw_actions::{
    encode_aim, Action, ContainerOp, HandoffKind, InvOp, BREAK_NO_DROP, BREAK_TO_GROUND,
    FROM_CURSOR, FROM_HELD,
};
pub use mw_runtime::action::Reject;

/// 动作钩子在本地调度里的标识。
pub const ACTIONS_ID: &str = "base:actions";
/// 单机玩家在各域里的编号。
pub const LOCAL_PLAYER: u64 = 1;

/// 一条请求的结果，按到达序排列。
#[derive(Clone, Debug)]
pub struct ActionResult {
    /// 本机玩家的操作序号，逐条递增，回放对照用。
    pub op: u64,
    /// 请求本体。
    pub action: Action,
    /// 通过时是回执字节，被拒绝时是原因；被拒绝时没有任何状态改变。
    pub outcome: Result<Vec<u8>, Reject>,
    /// 交接类别，单机不落日志，只供对照。
    pub handoff: Option<HandoffKind>,
}

/// 动作宿主的跨帧状态：历练账本与铭刻运行期状态。
#[derive(Default)]
pub(crate) struct ActionHost {
    pub progress: mw_items::PlayerProgress,
    pub ench: enchant_runtime::EnchantRuntime,
}
