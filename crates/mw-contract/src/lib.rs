//! 工程合同的规则：区域办事处的一张订单，要几座厂的成品按规格、按批次凑齐。
//!
//! 只认坐标、物品键和游戏时间，不读世界，不认识方块、物品表、电力和画面。
//!
//! - [`Book`] 是合同清单，从数据文件读；
//! - [`Board`] 记一个世界里全部合同走到哪，宿主经 [`Depot`] 交收货物；
//! - 办事处收齐一期的分项后，就地结款，或封成成套箱运到工地；
//! - 送样通过的分项整批免检，不送样就逐批占检测台；
//! - 不限时、不罚款。用不上的货原样退到出货口，任何操作都不毁货。
//!
//! 时间按固定 50 毫秒一刻推进，任意分步结果一致。数值全部暂定。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod actions;
mod board;
mod book;
mod finished;
mod office;
mod progress;
mod site;
mod view;

pub use board::{Board, Depot, Pos, Stock};
pub use book::{Book, BookError, Brick, Contract, Kind, Lot, Phase, SiteRule, Spec};
pub use finished::Finished;
pub use progress::{Progress, Stage};
pub use view::{LotView, OfficeState, OfficeView, Sample, SiteState, SiteView};

/// 一刻的游戏时间，毫秒。
pub const TICK_MS: u64 = 50;
/// 检测一套样品要多久（毫秒，暂定）。
pub const SAMPLE_MS: u64 = 60_000;
/// 不送样时一批最多几件（暂定）。
pub const BATCH: u64 = 16;
/// 不送样时检一批要多久（毫秒，暂定）。
pub const BATCH_MS: u64 = 20_000;
/// 一个办事处最多用几座检测台。
pub const MAX_BENCHES: u8 = 4;
