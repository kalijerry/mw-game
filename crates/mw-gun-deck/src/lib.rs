//! 把舰炮规则接到载具的方块上：认炮塔、把车身当船体、把世界当地形、算打坏哪些格。
//!
//! `mw-gunnery` 不认识方块和附着空间；本包补上这一层，服务端结算和客户端预画共用。
//! 这里把载具空间的格子减去一个原点（[`CraftHull::origin`]）换成船体局部格。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod damage;
mod frame;
mod hull;
mod turrets;

pub use damage::{broken_cells, hull_damage, HullDamage};
pub use frame::{GunAction, GunFrame, GunOrder, GunState, Shot, Strike};
pub use hull::{CraftHull, Land};
pub use turrets::{turrets, GunBlocks, GunSeat};
