//! 仪表和自动调节的规则：测点读数、三旋钮调节器、联锁。
//!
//! 全是整数、没有随机数，同样的输入得同样的结果。本包不依赖世界和机器：
//! 读数从哪台设备来、结果用在哪条产线上，由接线模块决定。
//!
//! - [`Sensor`]：测温度、压力、流量，有量程，分气动和电动。
//! - [`Regulator`]：三个旋钮对上工艺的脾气，波动就小。
//! - [`Interlock`]：波动越线时停机还是放行。
//! - [`stock`]：库存读数和带上下线的阈值开关。

mod loop_;
mod sensor;
pub mod stock;

pub use loop_::{Effect, Interlock, Knobs, Process, Regulator};
pub use sensor::{Drive, Quantity, Range, ReadError, Sensor};
