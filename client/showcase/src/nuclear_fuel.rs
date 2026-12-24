//! 核电站样板的燃料厂房：两座大堆芯退下来的燃料棒经物料管送进同一口乏燃料水池。
//!
//! 大堆芯烧完第一批要四个多小时，所以开工时先往池里放半池燃料。

/// 水池控制器的方块名。
pub(crate) const BASIN: &str = "fuel_basin_controller_t6";
/// 收料口与水罐，相对控制器，下同。
pub(crate) const HOT: [i32; 3] = [-6, 0, 5];
/// 冷却燃料棒的出料口。
#[cfg(test)]
pub(crate) const COOLED: [i32; 3] = [6, 0, 5];
/// 水罐。
#[cfg(test)]
pub(crate) const TANK: [i32; 3] = [2, 0, 12];
/// 一件组件的根数。
pub(crate) const ASSEMBLY: u32 = 9;
/// 先放进池里的件数：一座满功率大堆芯常年占的格数。
pub(crate) const STOCK: u32 = 32;
