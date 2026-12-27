//! 外域前哨的生保账：氧、二氧化碳、水、热，全部整数，只按游戏秒推进。
//!
//! 本库只算账：宿主给出这一段时间里站里的人数、通到的电力和装了哪些设备，
//! [`Outpost::advance`] 返回账面是否还能住人。房间是否密闭、设备摆在哪、方块和物品
//! 对应哪台设备，都由宿主决定（密闭检测见 `mw-enclosure`）。
//!
//! - 相同输入按任意步长推进，结果一致：内部逐秒结算，不足一秒的毫秒记下来。
//! - 缺一样就动用应急储备；储备耗尽后报 [`Status::Evacuate`]，账和设备都不损坏。
#![warn(missing_docs)]

mod cycle;
mod devices;

pub use cycle::{Outpost, Shortage, Status, Step};
pub use devices::{Device, Fitting, CAPACITY, COMFORT_LIMIT, RESERVE_SECONDS};
