//! 培养罐、实验室队列和性状预览的规则。
//!
//! 使用整数游戏时间推进培养罐、实验室作业队列与性状概率预览。
#![forbid(unsafe_code)]
#![warn(missing_docs)]
pub mod bio_culture_vat;
mod codec;
mod colony;
mod jobs;
mod lab;
mod preview;
mod ratio;
mod recipes;
mod stall;
mod vat;
mod vat_save;
mod vat_types;
pub use colony::*;
pub use jobs::*;
pub use lab::*;
pub use preview::*;
pub use ratio::*;
pub use recipes::*;
pub use stall::*;
pub use vat::*;
