//! 立体仓库：货架格、入库台、出库台，一台堆垛机在巷道里一趟一趟地存取。
//!
//! 只认坐标、货物编号和游戏时间，不读世界，不认识方块、电力、存档文件和画面。
//! 宿主报上货架在巷道里的位置，把货放进入库台、从出库台取走，按 [`Bays::advance`] 推进，
//! 画面按 [`CraneAt`] 画堆垛机。
//!
//! - 每件货只在一处：入库台、堆垛机上、货架格、出库台。
//! - 按固定 50 毫秒游戏刻推进，任意分步结果一致。
//! - 货架满了货就留在入库台，拆掉货架时格子里的货退给宿主，不丢。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod bay;
mod crane;
mod save;

pub use bay::{Bays, Spot, Stock, CELL, DOCK, PALLET};
pub use crane::{travel_ms, CraneAt, HANDLE_MS, LEVEL_MS, STEP_MS};
pub use save::LoadError;

/// 一刻的游戏时间，毫秒。
pub const TICK_MS: u64 = 50;

/// 整数坐标。
pub type Pos = [mw_coord::Coord; 3];
