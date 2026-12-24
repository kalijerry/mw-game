//! 一条追踪事件的字段。

/// 操作走到了哪一步。编码值固定，新增只往后排。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 按键（或这一帧选定了动作）。
    Press = 1,
    /// 主线程交给联机线程排队。
    Queued = 2,
    /// 联机线程发出写请求；重试时 `attempt` 递增。
    Sent = 3,
    /// 回执没等到，向服务端核账。
    Query = 4,
    /// 联机线程拿到结论，见 `outcome`。
    Reply = 5,
    /// 结论交到主线程。
    Delivered = 6,
    /// 权威画面装进本机世界（改块类操作等到对应区块快照）。
    Effect = 7,
    /// 撤销本机预测。
    Rollback = 8,
}

/// 操作的种类。编码值固定，新增只往后排。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Action {
    /// 未归类。
    #[default]
    Other = 0,
    /// 近战攻击。
    Attack = 1,
    /// 射箭。
    Shoot = 2,
    /// 挖方块。
    Break = 3,
    /// 放方块。
    Place = 4,
    /// 右键使用或交互。
    Use = 5,
    /// 背包与窗口操作。
    Inventory = 6,
    /// 走路。只在被服务端拉回时记。
    Move = 7,
}

/// 操作的结论。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    /// 这一步还没有结论。
    #[default]
    None = 0,
    /// 服务端执行了。
    Applied = 1,
    /// 确认没有执行。
    NotExecuted = 2,
    /// 从没发出去。
    NotSent = 3,
    /// 不知道执行没有。
    Unknown = 4,
    /// 还没发出就被更新的同类操作顶掉，不算失败。
    Superseded = 5,
}

/// 服务端拒绝的原因：哪条规则、实际值、上限。
///
/// `rule` 是 [`crate::RULES`] 里的下标；距离类的值以毫米计，时间类以毫秒计。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reject {
    /// 规则编号。
    pub rule: u16,
    /// 实际值。
    pub actual: f64,
    /// 上限。
    pub limit: f64,
    /// 相关对象编号，没有就是 0。
    pub object: u64,
}

/// 一条事件。坐标是世界坐标（格）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// 记录器给的稳定编号，从 1 起，0 表示还没记下。文本里写作 `ev=`。
    pub ev: u64,
    /// 记录器起点以来的微秒数，由 [`crate::OpLog`] 填。
    pub t_us: u64,
    /// 本机贯穿编号，一局会话内唯一。
    pub trace: u64,
    /// 线上操作号，还没分到是 0。
    pub op: u64,
    /// 服务端时钟下的微秒时刻，服务端没给是 0。
    pub server_us: u64,
    /// 哪一步。
    pub kind: Kind,
    /// 哪种操作。
    pub action: Action,
    /// 结论，只在 `Reply`、`Delivered`、`Query` 上有。
    pub outcome: Outcome,
    /// 第几次发送，从 0 起。
    pub attempt: u8,
    /// 发出时本机看到的自己脚底位置，只在 `Press`、`Queued` 上有。
    pub own: Option<[f64; 3]>,
    /// 发出时本机看到的目标位置（格子角或生物脚底），只在 `Press`、`Queued` 上有。
    pub target: Option<[f64; 3]>,
    /// 拒绝原因。
    pub reject: Option<Reject>,
}

impl Event {
    /// 只填步骤、编号和种类，其余留空。
    pub fn new(kind: Kind, trace: u64, action: Action) -> Self {
        Self {
            ev: 0,
            t_us: 0,
            trace,
            op: 0,
            server_us: 0,
            kind,
            action,
            outcome: Outcome::None,
            attempt: 0,
            own: None,
            target: None,
            reject: None,
        }
    }
}

impl Kind {
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        use Kind::*;
        [
            Press, Queued, Sent, Query, Reply, Delivered, Effect, Rollback,
        ]
        .into_iter()
        .find(|k| *k as u8 == code)
    }
}

impl Action {
    pub(crate) fn from_code(code: u8) -> Self {
        use Action::*;
        [Attack, Shoot, Break, Place, Use, Inventory, Move]
            .into_iter()
            .find(|a| *a as u8 == code)
            .unwrap_or(Other)
    }
}

impl Outcome {
    pub(crate) fn from_code(code: u8) -> Self {
        use Outcome::*;
        [Applied, NotExecuted, NotSent, Unknown, Superseded]
            .into_iter()
            .find(|o| *o as u8 == code)
            .unwrap_or(None)
    }
}
