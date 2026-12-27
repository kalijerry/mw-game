//! 大件运输的规则：超限件有尺寸和重量，走哪条路、用什么车、怎么吊、拆不拆，都在这里算。
//!
//! 用法：内容方用 [`Piece`] 描述一件大设备，用 [`Carrier`] 描述平板车、长大件货车或驳船，
//! 把路线切成一段段 [`Leg`]，调 [`check`] 得到能否通行，不能时指出是哪一段、卡在哪一项；
//! 通行时间用 [`travel_secs`]。吊装用 [`Crane`] 和 [`lift`]，拆件预拼用 [`split`]。
//! 全部整数运算，只由输入决定，与帧率、线程数和推进方式无关。
//! 本包不依赖世界、物品和机器；路段的数据由接线方从世界里量出来。

mod crane;
mod prefab;
mod route;

pub use crane::{lift, Crane, LiftPlan, LiftRefusal, TANDEM_PERCENT};
pub use prefab::{split, Assembly, MAX_PARTS, SECS_PER_JOINT};
pub use route::{check, travel_secs, Blocked, Carrier, Leg, Limit, Mode};

/// 一件超限件：长、宽、高按格，重量按吨。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub length: u32,
    pub width: u32,
    pub height: u32,
    pub tonnes: u32,
}
