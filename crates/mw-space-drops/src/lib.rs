//! 掉落物脚下的地：主世界的方块，加上会转动的大环。
//!
//! 进了一座环的重力范围、下面又没有主世界的地面托着，掉落物就归那座环：之后只在环的格子坐标里动，
//! 朝环面落，环转到哪它跟到哪。规则只有这一份，单机和服务端共用。
//!
//! [`Ground`] 直接读方块，给借得到世界的宿主用；[`Gathered`] 事先抄下每个掉落物周围的几格，
//! 给掉落物在别处推进、借不到世界的宿主用。不推进掉落物，也不推进环的姿态。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod gather;
mod ground;

pub use gather::Gathered;
pub use ground::{Deck, Ground};
