//! 全厂统筹的规则：统筹台把一张总单拆到同一张库网里的各座厂房，再盯着最慢的一环补产。
//!
//! - [`split`]：按各厂会做什么、多快、库里有多少，把一张总单拆成每座厂的份额；
//! - [`Works`]：世界里的统筹台、厂务口、打包器和拆包器，按游戏时间一秒一秒推进；
//! - 送料、收料和查库存由宿主实现 [`Io`]，这里不认识库网、厂房和电网；
//! - 跨维度的来往只在这里记“想要什么”（[`Works::set_asks`]、[`Works::shorts`]），
//!   胶囊怎么飞由宿主按 [`capsule`] 的规则排。
//!
//! 不管怎么失误都只会停下等料：没有任何一步会毁掉货物或设备。数值全部暂定。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod capsule;
mod desk;
mod feed;
mod floor;
mod order;
mod run;
mod save;
mod site;
mod split;
mod trips;
mod view;

pub use floor::{Floor, Fluid, Load, Step};
pub use order::{Io, Kind, Order, MAX_ORDERS, QTYS};
pub use site::{Block, Net, Works, CHANNELS, DESK_POWER, PACKER_POWER, UNPACKER_POWER};
pub use split::{split, Split, Task};
pub use trips::{Berth, Named, Stop, Trip, Trips, Yard, MAX_TRIPS, PATIENCE_MS, WORTH};
pub use view::{DepotView, DeskState, DeskView, LineView};

/// 物品编号，宿主自己的编号。
pub type Item = u32;
