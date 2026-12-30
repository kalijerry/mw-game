//! 无图形模拟部件的回放与基准约定。
//!
//! 定义命令日志、确定性回放、检查点对比、基准注册运行与结果统计序列化接口。
#![forbid(unsafe_code)]
#![warn(missing_docs)]
mod cases;
mod checkpoint;
mod commands;
mod replay;
mod results;
mod stats;
pub use cases::*;
pub use checkpoint::*;
pub use commands::*;
pub use replay::*;
pub use results::*;
pub use stats::*;
