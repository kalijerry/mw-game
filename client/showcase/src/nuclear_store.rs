//! 核电站样板的干式贮存场：水池凉透的燃料棒沿管道过来，余热发的电充进旁边两台电池。
//!
//! 池里第一批燃料要两个多小时才凉透，所以开工时先往贮存场放半场。

/// 贮存场控制器的方块名。
pub(crate) const STORE: &str = "dry_store_controller_t6";
/// 收料口，相对控制器。
pub(crate) const COOLED: [i32; 3] = [-4, 0, 0];
/// 两台电池，相对控制器。
#[cfg(test)]
pub(crate) const BATTERIES: [[i32; 3]; 2] = [[-2, 0, 10], [2, 0, 10]];
/// 一件组件的根数。
pub(crate) const ASSEMBLY: u32 = 9;
/// 先放进来的件数。
pub(crate) const STOCK: u32 = 32;
