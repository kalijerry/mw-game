//! 超重核素热线的纯规则：打靶出料、边走边衰变、快速分离、冷冻锁存、稳定化。
//!
//! 半衰期就是工序：料不停地变，路上和机器里花的每一秒都在损失目标核素。
//! 本包不读世界、不认识方块、电力和物品；调用方给出设备、设备之间走管道要几秒、
//! 每台此刻的电和料，[`Line::second`] 把整条线推进一个游戏整秒。
//!
//! - 全部整数。时间只按整秒走，所以一次推进一小时和推进三千六百次得到同样的结果。
//! - 失误（断电、没去处、缺中子源）只让料继续衰变成副产，不毁设备。
//! - 数值见 [`table`] 和 [`cell`] 里的常量，暂定待平衡。
#![warn(missing_docs)]

pub mod cell;
mod line;
pub mod table;

pub use cell::{Cell, Kind, Run, Thickness};
pub use line::{Flight, Goods, Line, Supply, PER_ITEM};
pub use table::{Batch, Nuclide, UNIT};

/// 一格的位置，也是设备的编号。
pub type Site = [mw_coord::Coord; 3];
