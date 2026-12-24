//! 核电站样板的余热利用：右边机组把冷水烧成温水，沿管道送进南墙外的四座温室。

/// 温室控制器的方块名。
pub(crate) const HOUSE: &str = "greenhouse_t4";
/// 温室站点的命令目标。
pub(crate) const TARGET: &str = "base:greenhouses";
/// 每座种几株。四座种满也用不完一台机组的温水，这里种一半看得出收成就行。
pub(crate) const PLANTS: usize = 16;
