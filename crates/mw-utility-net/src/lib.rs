//! 园区管廊的纯规则：进口站把蒸汽、副产气或压缩空气送进管廊，出口站取出，气柜稳压。
//!
//! 调用方每个游戏秒给出管廊格子和各站的现状，[`solve`] 返回这一秒每站进出多少；本包不记状态、
//! 不读世界、不认识方块和机器，全部整数运算，输入顺序不影响结果。流量单位是毫升。
//!
//! 规则（数值见 [`Class`]、[`Pipe`]，暂定待平衡）：
//! - 相连的管子是一张网，一张网只走一种流体；混进第二种整张停送。
//! - 网里每一格都有损失，按介质、管径和保温算，所以蒸汽管要短、要保温，远处放低温用户。
//! - 管径有上限：从出口站沿最短路回到供方，途经格子的余量不够只能分到余量。
//! - 优先级小的出口先分，同一级按需求比例分。
//! - 气柜收下用不完的部分。存量低于四分之一时只供给第 0 级出口；高于九成的部分排去放空口。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod net;
mod pipe;
mod solve;

pub use pipe::{Bore, Class, Pipe, Wrap};
pub use solve::{solve, Flow, Holder, Inlet, Net, Outlet, Short};

/// 一格的位置。
pub type Cell = [mw_coord::Coord; 3];

/// 气柜低位线，千分比：低于它只供第 0 级出口。
pub const RESERVE_PERMILLE: u64 = 250;
/// 气柜高位线，千分比：高于它的部分放空。
pub const FULL_PERMILLE: u64 = 900;
