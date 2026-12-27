//! 建成的大工程做什么用：按游戏时间产出物资，或把远端台子收到的急件运回来、把人送过去。
//!
//! 不认识具体工程：哪项工程有哪种用途写在数据里。分期和验收归 `mw-contract`，
//! 这里只读它的 [`Finished`](mw_contract::Finished) 清单，经 [`Depot`] 交收货物。
//!
//! - 产出送不出去就停机，最多欠一批，不凭空丢货也不越攒越多；
//! - 货运只搬现成的货，搬不进终点的留在干线上，下次接着送；
//! - 时间按毫秒累加，任意分步结果一致。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod exit;
mod line;
mod service;

pub use exit::{exit_clear, HEIGHT, LENGTH, WIDTH};
pub use line::Lines;
pub use service::{Service, ServiceError, Services};
