//! 量子机的纯规则：一座塔带得动多少量子位、多容易出错、一道题要算多久。
//!
//! 全部整数运算，不用随机数：出错率折成“平均要重算几遍”，直接乘进耗时。
//! 本包不认识方块、物品和电网，由宿主每秒给出 [`Rig`]，再收下 [`Runner::second`] 报来的事。
//!
//! - 芯片给物理位，控制线决定用得上几个，线和芯片都往最冷的一级带热；
//! - 热量超过制冷能力，出错率按平方涨，超过两倍就停机回温；
//! - 旁边有大电机会添噪声，屏蔽板能挡掉；
//! - 纠错距离越大，一个逻辑位占的物理位越多，长题越靠得住；
//! - 专用机不用纠错也不挑控制线，但只解一类题，也慢得多。
//!
//! 条件变差只会停下等着，进度不丢，设备不会坏。数值全部暂定。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod job;
mod rig;
mod runner;

pub use job::{plan, Distance, Plan, Task, TAPES_PER_JOB};
pub use rig::{Block, Machine, Rig, State, HEAT_CAP, PAIRS_PER_MOUNT, PHYSICAL_PER_PAIR};
pub use runner::{Event, Runner, CALIBRATE_EVERY, CALIBRATE_SECS};
