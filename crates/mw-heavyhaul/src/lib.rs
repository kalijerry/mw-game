//! 大件运输的规则：超限件有尺寸和重量，走哪条路、用什么车、怎么吊、拆不拆，都在这里算。
//!
//! 用法：内容方用 [`Piece`] 描述一件大设备，用 [`Carrier`] 描述平板车、长大件货车或驳船，
//! 把路线切成一段段 [`Leg`]，调 [`check`] 得到能否通行，不能时指出是哪一段、卡在哪一项；
//! 通行时间用 [`travel_secs`]。吊装用 [`Crane`] 和 [`lift`]，拆件预拼用 [`split`]。
//! 全部整数运算，只由输入决定，与帧率、线程数和推进方式无关。
//! 本包不依赖世界、物品和机器；路格的数据由接线方从世界里量出来。
//!
//! 游戏里的流程由 [`Depot`] 走：发运场备好料和车，沿 [`Grid`] 量出的路线把件运到就位座，
//! 货经 [`YardIo`] 进出；能发运的件列在 [`JOBS`]。

mod crane;
mod depot;
mod grid;
mod haul;
mod job;
mod prefab;
mod route;
mod save;

pub use crane::{lift, Crane, LiftPlan, LiftRefusal, TANDEM_PERCENT};
pub use depot::{Delivery, Depot, Run, Stall, YardView};
pub use grid::{Cell, Grid, Route, DECK_BRIDGE, ROAD_BRIDGE};
pub use haul::{YardIo, CARRIERS, CRANES};
pub use job::{Job, CRADLE, JOBS};
pub use prefab::{split, Assembly, MAX_PARTS, SECS_PER_JOINT};
pub use route::{check, travel_secs, Blocked, Carrier, Leg, Limit, Mode};
pub use save::LoadError;

/// 世界格子坐标。
pub type Pos = [mw_coord::Coord; 3];

/// 一件超限件：长、宽、高按格，重量按吨。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub length: u32,
    pub width: u32,
    pub height: u32,
    pub tonnes: u32,
}
