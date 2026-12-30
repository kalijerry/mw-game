//! 随身装备、背包、睡袋、黑暗度与照明规则及状态编解码。
//!
//! 物品标识、堆叠上限与游戏时钟由宿主提供。
#![forbid(unsafe_code)]
#![warn(missing_docs)]
mod bedroll;
mod dark;
mod exped;
mod flood;
mod pack;
mod save;
pub use bedroll::*;
pub use dark::*;
pub use exped::*;
pub use flood::*;
pub use pack::*;
pub use save::WearState;

/// 装备与背包规则操作失败时返回的错误。
#[derive(Debug, PartialEq, Eq)]
pub enum WearError {
    /// 容器空间不足，无法容纳全部物品。
    Full,
    /// 当前操作不符合规则，携带中文原因说明。
    NotAllowed(&'static str),
    /// 过滤列表中的物品种类超过上限。
    TooMany,
    /// 所需资源不足或为空，携带中文原因说明。
    Empty(&'static str),
    /// 黑暗度只允许调暗，不允许调亮。
    OnlyLower,
}
impl std::fmt::Display for WearError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Full => "背包已满",
            Self::NotAllowed(s) | Self::Empty(s) => s,
            Self::TooMany => "最多过滤 9 种物品",
            Self::OnlyLower => "只能调暗",
        })
    }
}
