//! 发射场的规则：火箭由转运车送上发射台，加注、倒计时、升空，返回舱和助推级按时回来。
//!
//! 只认坐标、货物编号和游戏时间，不读世界，不认识方块、电力、存档文件和画面。
//! 宿主把火箭和推进剂放进来、从回收区取走，按 [`Launches::advance`] 推进，画面按 [`PadView`] 画。
//!
//! - 收下的火箭只在一处：转运车上、发射台上或者天上。
//! - 点火那一刻火箭就没了，换成天上的 [`Flight`]；每趟飞行只在回来时交一次货，读档接着飞，不会重来。
//! - 按固定 50 毫秒游戏刻推进，任意分步结果一致。
//! - 飞行不靠发射台活着：台子拆了，回来的东西落到最近的另一座，一座都没有就等着。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod orbit;
pub use orbit::{Cargo, Orbit};
mod pad;
mod save;
mod yard;

pub use pad::{Phase, CAN_MS, CLIMB_MS, COUNT_MS, LAND_MS, TANK};
pub use save::LoadError;
pub use yard::{Flight, Launches, PadView, Scrapped};

use std::collections::BTreeMap;

/// 方块坐标。
pub type Pos = [mw_coord::Coord; 3];
/// 货物编号与件数，不含零件数的条目。
pub type Stock = BTreeMap<u32, u64>;

/// 一刻的游戏时间，毫秒。
pub const TICK_MS: u64 = 50;

/// 一种火箭。存档只记它在表里的序号，所以表的先后不能改。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    /// 每批货在轨道站的交接，普通飞行不经过轨道站。
    pub cargo: Option<Cargo>,
    /// 火箭的货物编号，载荷已经装在里面。
    pub rocket: u32,
    /// 飞一次要多少罐推进剂。
    pub cans: u64,
    /// 从点火到返回舱落地多久，毫秒。
    pub mission_ms: u64,
    /// 货分几批回来，至少 1。第一批在 `mission_ms` 落地，之后每批晚 `batch_gap_ms`。
    pub batches: u8,
    /// 两批之间隔多久，毫秒。
    pub batch_gap_ms: u64,
    /// 每一批带回什么。
    pub gains: Vec<(u32, u64)>,
    /// 飞回发射台的助推级；一次性火箭为 `None`。
    pub booster: Option<u32>,
}
