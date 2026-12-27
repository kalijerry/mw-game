//! 束流：一条束线由直线注入段和可选的储存环组成，算出到终端还剩多少束、能量多高，
//! 以及哪种终端用得上。全部是整数运算，结果只由摆法决定，和推进频率、线程数无关。
//!
//! 用法：把注入段从离子源到终端的部件按顺序交给 [`transport`]，有储存环就同时给出绕一圈的部件；
//! 得到的 [`Beam`] 交给 [`Terminal::rate`] 问这个终端用不用得上，分给几个终端时再过一遍 [`shared`]。
//!
//! 本包不依赖世界、物品和机器：认方块、供电和冷却由接线模块负责。数值都是暂定。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod line;
mod terminal;

pub use line::{
    transport, Beam, Fault, Particle, Piece, CAVITY_MEV, FOCUS_SPAN, MIN_BENDS, RING_TURNS,
};
pub use terminal::{shared, Reject, Terminal, MIN_INTENSITY};
