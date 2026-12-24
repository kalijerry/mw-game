//! 单机动作接线：把挖掘、放置、拾取、背包点选与箱包互转交给 `mw-actions` 编排。
//!
//! 宿主只做三件事（见 `docs/design/foundation/actions-contract.md` 第 3 节、`simulation-hosts.md` 第 3 节）：
//! 1. 界面与每帧输入把请求放进 `Frame.requests`（到达序即队列序，毫秒取本步 `Interval.to`）；
//! 2. [`ACTIONS_ID`] 钩子在 `Stage::Commands` 先于其他钩子运行，按到达序逐条取请求，
//!    从单机状态构造 `BaseViews`，调 `mw_actions::base::run_base`，通过后调各域 `commit`；
//! 3. 结果写进 `Frame.results`，同一步内完成，即提交点。
//!
//! 各域 `View` 默认 `'static`，借用 `PlayState` 的字段做不了视图，所以每条请求前取一份
//! 以眼位为中心的地形窗口快照（见 [`snapshot`]），玩家与箱子则装进域状态再把结果写回原处
//! （见 [`bridge`]），掉落直接用 `Loose` 持有的 `DropsSystem`。存档格式不变。
//!
//! 本接线不能表达的情形仍走原来的直接写路径，见 `docs/design/foundation/actions-contract.md`
//! 第 5 节 D1 的补注：状态族变体放置、工具不足的挖掘、玩法包接管的方块。熔炉与箱子一样借进容器域，见 `bridge`。

mod bridge;
pub(crate) mod enchant;
pub(crate) mod enchant_break;
pub(crate) mod enchant_break_plan;
pub(crate) mod enchant_runtime;
pub(crate) mod enchant_xp;
#[cfg(feature = "factory")]
mod held;
#[cfg(feature = "factory")]
mod place_rules;
mod run;

#[cfg(feature = "factory")]
pub(crate) use bridge::open_players;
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

/// 动作宿主的跨帧状态：操作序号、外部队列、结果、地形域计数与历练账本。
#[derive(Default)]
pub(crate) struct ActionHost {
    #[cfg(feature = "factory")]
    pub next_op: u64,
    pub results: Vec<ActionResult>,
    pub progress: mw_items::PlayerProgress,
    pub ench: enchant_runtime::EnchantRuntime,
}
