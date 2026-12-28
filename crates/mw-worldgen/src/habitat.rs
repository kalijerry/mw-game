//! “什么东西长在哪”：从生成阶段实际用的矿床表、装饰表和树种规则推出分布，供界面查询。
//!
//! 这里只读各阶段的表，不另抄数值；改了表这里跟着变。高度分布是期望值，不含洞穴挖空。

mod surface;
mod underground;

pub use surface::{surface, Growth, Zone};
pub use underground::{deposits, overworld, OreProfile, PROFILE_HEIGHT};
