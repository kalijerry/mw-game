//! 敌舰怎么开、怎么打：看到敌我情况后给出车钟、舵和舰炮指令。
//!
//! 宿主把这一刻看到的东西填进 [`Sight`]，[`Captain::decide`] 返回 [`Orders`]：
//! 车钟和舵交给船的驾驶，[`GunOrder`] 交给 `mw_gunnery::Gunnery`。
//!
//! # 约定
//!
//! - 每 [`DECIDE_MS`] 毫秒游戏时间决策一次。宿主把舰炮推进到 [`Captain::due_ms`]
//!   再调用，推进分几次都得到同样的结果。提前调用返回 `None`。
//! - 船首朝局部 `-z`，舵向右为正，和 `mw_vehicle::Controls` 一致。
//! - 落点只报本舰打出的弹：出膛时宿主记下 `ShellId`，之后把它的落水、落地和命中填进
//!   [`Sight::falls`]。敌舰靠这些修正落点；目标改变航向或航速，修正会打折扣。
//! - 全部状态在 [`Memory`] 里，存档存它、种子和 [`Profile`] 即可。
//! - 不读时钟，不认识存档、网络、画面和方块，也不决定船在哪里生成。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod angle;
mod captain;
mod gunner;
mod helm;
mod orders;
mod profile;
mod sight;
mod solve;

pub use captain::{Captain, Memory, Phase, DECIDE_MS};
pub use orders::{GunOrder, Orders, Telegraph};
pub use profile::{Profile, Skill, Style};
pub use sight::{Condition, Contact, Fall, Gun, OwnShip, Sight};
