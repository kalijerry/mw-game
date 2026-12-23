//! 生物和没人开的小载具在会动的空间里：踏上甲板、站在上面、滑动、离开。
//!
//! 踏上去的那一刻只换表示方法，外层速度不变；之后靠脚下的摩擦慢慢跟上，摩擦不够就打滑。
//! 旋转空间站里没有另加的吸力，站得住全靠离心力，停转就飘起来。受力和参考系换算都用
//! `mw-physics`，本包不另写一份。
//!
//! 每个物理步的次序：
//!
//! 1. 宿主照常推进主世界里的生物，跳过 [`Passengers::holds`] 的那些。
//! 2. 宿主给出各空间这一刻的姿态和方块（[`Deck`]）以及主世界（[`Stage`]），调用 [`Passengers::step`]。
//! 3. 把返回的位置和速度写回台账。它们都是外层世界的，不认识空间的部分照旧能用。
//!
//! 本包不写方块、不改台账、不读时钟，同样的输入得到同样的结果。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod board;
mod body;
mod book;
mod gait;
mod rider;
mod roll;
mod stage;

pub use body::Build;
pub use book::{rideable_on_deck, REST_MS};
pub use mw_player::WorldView;
pub use roll::{Moved, Passengers, Place, Walker};
pub use stage::{deck_view, steps_between, Deck, Stage};
