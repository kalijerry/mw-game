//! 仪式规则。
//!
//! Independent rules for rituals. All resources and game time come from the host.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
mod altar;
mod brew_base;
mod cauldron;
mod data;
mod feed;
mod life;
pub mod magic_life_essence_altar;
pub mod magic_life_essence_altar_later;
pub mod magic_ritual_circles_1;
pub mod magic_ritual_circles_2;
pub mod magic_ritual_circles_later;
mod node;
mod overcharge;
mod replicate;
mod warp;

pub use altar::*;
pub use cauldron::*;
pub use data::*;
pub use feed::*;
pub use life::*;
pub use node::*;
pub use overcharge::*;
pub use replicate::*;
pub use warp::*;

/// 十种谐质的数量数组，下标对应本模块导出的谐质常量。
pub type Vec10 = [u32; 10];
/// 谐质下标：刚。
pub const RIGID: usize = 0;
/// 谐质下标：流。
pub const FLOW: usize = 1;
/// 谐质下标：炽。
pub const HEAT: usize = 2;
/// 谐质下标：腐。
pub const DECAY: usize = 3;
/// 谐质下标：韧。
pub const TOUGH: usize = 4;
/// 谐质下标：铸。
pub const CAST: usize = 5;
/// 谐质下标：锈。
pub const RUST: usize = 6;
/// 谐质下标：汽。
pub const STEAM: usize = 7;
/// 谐质下标：泥。
pub const SILT: usize = 8;
/// 谐质下标：烬。
pub const ASH: usize = 9;

/// 仪式与法阵规则校验失败时的错误类型。
#[derive(Debug, PartialEq, Eq)]
pub enum RiteError {
    /// 资源或材料不足，值为缺口数量。
    Insufficient(u32),
    /// 法阵阶数、核心档位或稳定度未达到要求。
    TierTooLow(String),
    /// 容量不足或数值超出可表示上限。
    NoCapacity,
    /// 超出规则允许的次数、等级或数量上限。
    OverLimit(String),
    /// 槽位、负荷或同类限制已满。
    Full(String),
    /// 不满足前置条件或其他被规则拒绝的情况。
    Refused(String),
}
impl std::fmt::Display for RiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Insufficient(n) => write!(f, "还缺 {n}"),
            Self::NoCapacity => f.write_str("容量不足"),
            Self::TierTooLow(s) | Self::OverLimit(s) | Self::Full(s) | Self::Refused(s) => {
                f.write_str(s)
            }
        }
    }
}
fn millis(n: u32, rate: u32) -> u64 {
    if n == 0 {
        0
    } else if rate == 0 {
        u64::MAX
    } else {
        (1000 * u64::from(n)).div_ceil(rate.into())
    }
}
