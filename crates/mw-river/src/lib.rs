//! 梯级水库的纯规则：来水、蓄水、发电、生态流量、泄洪和泥沙。
//!
//! 公开接口只有数据和整秒结算，不认世界、方块和存档：宿主把坝体围出的库容、
//! 当前需要的出力交进来，拿回发出的电和副产的泥沙。全部用整数，按整秒推进，
//! 所以分几次推进结果都一样。
//!
//! - 水位越高，同样一份水发的电越多，但离泄洪越近，接不住下一场来水。
//! - 上游放出和泄掉的水，就是下游这一秒的来水，要一起排。
//! - 每秒至少放出生态流量（库里有水时），这部分照样发电。
//! - 来水带泥沙，沉在库底占库容；清出来的泥沙是建材。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod cascade;
mod reservoir;
mod season;

pub use cascade::{step_cascade, CascadeStep};
pub use reservoir::{Reservoir, Step};
pub use season::{inflow_per_s, Season, SEASON_S};
