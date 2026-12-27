//! 靶件活化、水池冷却、热室拆解和同位素衰减的规则。
//!
//! 全是整数和游戏时间，没有随机数。本包不依赖世界和机器：
//! 哪台设备照射、水池和热室摆在哪，由接线模块决定。
//!
//! - [`Product`]：长寿命做热源，中等的做探伤源，短寿命的做示踪剂。
//! - [`Irradiator`]、[`irradiate`]：辐照时间决定目标产物和杂质。
//! - [`cooling`]：冷却越久，热室要的屏蔽越薄；屏蔽不够就按缺口扣产量。
//! - [`strength`]、[`expired`]：成品按半衰期衰减，过期只能回收。

mod cooling;
mod decay;
mod irradiate;

pub use cooling::{cooling, Cooling};
pub use decay::{expired, strength};
pub use irradiate::{irradiate, Irradiator, Product, Target};
