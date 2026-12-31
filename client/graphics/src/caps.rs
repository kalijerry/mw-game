//! 各项画质的名字、五档预设、单项覆盖和实际能力。只有数据和判断，不画东西，也不依赖界面。
//!
//! 一项画质一个文件，在 `caps/item/` 下：预设值、要用的通道、做到哪一步、怎么看出正在画，
//! 都写在自己的 [`Spec`] 里。做某一项时只改那个文件，不必碰这里。
//!
//! 四件事分开报告，见 [`ItemReport`]：玩家要什么、光影包给什么、设备缺什么、场景正在用什么。
//! 镜头在 [`crate::lens`]，和这里互不影响。
mod channel;
mod item;
mod level;
mod render;
mod report;
mod request;
pub mod samples;
mod supply;

pub use channel::{Channel, Channels};
pub use item::{Item, Ready, Spec, MOVING_LIGHT_LIMIT};
pub use level::Level;
pub use report::{resolve, ItemReport, Reason, Report};
pub use request::{tier_index, Request};
pub use supply::{DeviceSupply, PackSupply, Path};
