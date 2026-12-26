//! 训练器材共用的输入、逐口反馈和账目。

use crate::{Mark, Seat};
use mw_coord::Coord;

/// 世界格。观测点、目标和挡格共用同一坐标系。
pub type Cell = [Coord; 3];

/// 手持与墙孔使用左槽，多格双联装另有右槽。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    /// 手持练习器。
    Handheld,
    /// 安在一个墙孔的装置。
    Wall,
    /// 双联练习架。
    Twin,
}

/// 训练局的两个席位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// 观察员可以点名。
    Observer,
    /// 炮手可以手填和确认发射。
    Gunner,
}

/// 设备上的独立出口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// 左口或单口。
    Left,
    /// 双联架的右口。
    Right,
}

impl Side {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }
}

/// 本次确认使用的瞄准来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    /// 炮手当前的手瞄格。
    Direct,
    /// 观察员本次目视产生的点名。
    Marked(Mark),
}

/// 本次确认涉及的出口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Select {
    /// 左口或单口。
    Left,
    /// 只试右口。
    Right,
    /// 设备上所有出口。
    Both,
}

/// 同一确认中多个出口的配合方式。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// 就绪的出口各自放行。
    #[default]
    Ready,
    /// 有一个选中的出口未就绪，本次全部停下。
    Together,
}

/// 权威场景按实际出口给出的通行条件。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// 通畅且允许发射。
    #[default]
    Open,
    /// 遇到的首个阻挡格。
    Blocked(Cell),
    /// 禁射区或正在通行的货列。
    Forbidden,
}

/// 一次手填只从一个来源取一发。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Supply {
    /// 本口备架。
    Rack,
    /// 共享手提箱。
    Box,
}

/// 本次请求无法执行的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    /// 场景装配不完整，或安装点与姿态不合法。
    InvalidSetup,
    /// 非本职操作或席位已撤销。
    Unauthorized,
    /// 本代炮手已经处理过此号或更大的请求号。
    StaleRequest,
    /// 当前没有可供点名的新观测。
    NoSight,
    /// 所选出口已有一发在膛。
    AlreadyLoaded,
    /// 指定来源没有余弹。
    NoSupply,
    /// 该设备没有所选出口。
    NoOutlet,
    /// 游戏时刻不能倒退。
    TimeReversed,
    /// 游戏时刻已无法容纳这次飞行或冷却。
    TimeOverflow,
}

/// 一次确认中各个出口的最终结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// 未选中或该槽不存在。
    Skipped,
    /// 扣除一发并进入飞行，尚未判靶。
    Fired,
    /// 实际出口遇到的首个阻挡格。
    Blocked(Cell),
    /// 当前禁止放行。
    Forbidden,
    /// 本口膛与备架均空。
    Empty,
    /// 备架还有弹，需要手填。
    Unloaded,
    /// 本口已就绪，等齐条件未满足，须再次确认。
    Waiting,
    /// 选用的观测不可用或已经过期。
    LostSight,
    /// 仍在冷却。
    Cooling,
}

/// 已到达目标格的一发，按原请求和出口对应出膛记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Impact {
    /// 出膛时的炮手席位。
    pub gunner: Seat,
    /// 该席位的请求号。
    pub request: u64,
    /// 出膛口。
    pub side: Side,
    /// 实际到达的游戏时刻。
    pub at: u64,
    /// 到达时该格是否有翻牌靶。
    pub flipped: bool,
}

/// 当前账本。左、右、箱和已发四项之和在整局内不变。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ledger {
    /// 左口或单口，含膛内与备架。
    pub left: u32,
    /// 右口，含膛内与备架。
    pub right: u32,
    /// 箱内余量。
    pub chest: u32,
    /// 累计出膛，含空中尚未判靶的弹。
    pub fired: u32,
    /// 已发中尚在飞行的数量。
    pub flying: u32,
    /// 已发中成功翻牌的次数。
    pub flipped: u32,
}
