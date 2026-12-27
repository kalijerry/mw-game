//! 铁路货运：铁轨拓扑、闭塞分区、列车编组、装卸和燃料，按坐标和游戏时间推进。
//!
//! 不读世界，不认识方块、电网、存档文件和画面，也不做逐格物理。宿主把铁轨格、车站和装卸设备
//! 登记进来，经 [`StationIo`] 交接货物，按 [`Railway::advance`] 推进，画面用 [`Railway::marks`]。
//!
//! - 每件货、每辆车只在一处：车站库存或列车上。
//! - 按固定 50 毫秒游戏刻推进，任意分步结果一致。
//! - 列车进入下一段前要把到下一处可停股道（车站或会让轨）的分区全部占住，占不到就原地等。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod cargo;
mod dispatch;
mod line;
mod mark;
mod route;
mod run;
mod save;
mod schedule;
mod site;
mod station;
mod stock;
mod track;
mod train;
mod yard;

pub use line::MAX_STOPS;
pub use mark::TrainMark;
pub use route::{capacity, RoutePlan};
pub use save::LoadError;
pub use schedule::{Delivered, Event, FAST_SLOT, HAUL_DISTANCE, HEAVY_CARS, STREAK};
pub use site::Railway;
pub use station::{Equipment, Rules, Stall, StationIo, StationView, MAX_LINE, MAX_NEED, MAX_SLOT};
pub use stock::{Car, Cargo, Loco, Wagon, MAX_CARS};
pub use track::{Rail, Track};

/// 铁轨格、车站和设备的坐标。
pub type Pos = [mw_coord::Coord; 3];

/// 一刻的游戏时间，毫秒。
pub const TICK_MS: u64 = 50;
/// 车站隔多少刻做一次装卸和发车判断。
pub(crate) const STATION_TICKS: u64 = 20;
