//! 中继程序的套接字与线程部分；协议和状态在 `mw-relay`。
#![warn(missing_docs)]

mod join;
mod join_direct;
mod serve;

pub use join::{join, join_with_options};
pub use serve::serve;

/// 单个数据报的缓冲大小。
const BUFFER: usize = 65_536;
