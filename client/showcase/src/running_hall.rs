//! 会运转的样板厂房：各厂只给一份 [`Sample`] 数据（外壳、设备、管线、备料、成品），经本地服务器搭建、备料与核对。
//!
//! 供料放在厂外的抽屉柜和水罐里，成品进厂外的抽屉柜。读档后成品继续变多才算通过。

use crate::plants::off;
use mw_play::{HallPrint, HALL_PRINTS};
use mw_world::BlockPos;

/// 相对厂房西北下角的一格。
pub type Cell = [i32; 3];

/// 一座样板厂房。坐标都相对 `origin`。
pub struct Sample {
    /// 标识，也是样板存档名去掉 `campus-` 的部分。
    pub id: &'static str,
    /// 叫什么，用在报告里。
    pub name: &'static str,
    /// 场景说明。
    pub title: &'static str,
    /// 外壳的西北下角；这一层是地板，与地面齐平。
    pub origin: BlockPos,
    /// 照哪张厂房图纸搭，值是图纸的稳定键。
    pub print: &'static str,
    /// 厂外的管线、柜、罐和电源。
    pub parts: &'static [(Cell, &'static str)],
    /// 墙外的造型，依次铺满的长方体（两个对角，含）；不参与生产。
    pub yard: &'static [(Cell, Cell, &'static str)],
    /// 墙外停着的载具：图纸原点落在哪一格、哪种载具。照图纸摆成方块，车头朝北，只是摆设。
    pub parked: &'static [(Cell, &'static str)],
    /// 两头都能进出货的管线，用箭头定下往哪边流。
    pub arrows: &'static [(Cell, Cell)],
    /// 开工前往哪个柜子放什么、放多少件。
    pub goods: &'static [(Cell, &'static str, u32)],
    /// 开工前往哪个罐灌什么、灌多少毫升。
    pub fluids: &'static [(Cell, &'static str, u32)],
    /// 收成品的柜子与成品。
    pub product: (Cell, &'static str),
    /// 搭好后推进多久应当已经出货，毫秒。
    pub warm_ms: u64,
    /// 机位：名称、眼睛坐标、偏航、俯仰、时刻。
    pub views: &'static str,
}

/// 全部样板厂房。
pub const ALL: [&Sample; 16] = [
    &crate::chip_hall::SAMPLE,
    &crate::pack_hall::SAMPLE,
    &crate::steel_hall::SAMPLE,
    &crate::works_hall::SAMPLE,
    &crate::refinery_hall::SAMPLE,
    &crate::battery_hall::SAMPLE,
    &crate::chip_shop::SAMPLE,
    &crate::pack_shop::SAMPLE,
    &crate::car_hall::SAMPLE,
    &crate::car_shop::SAMPLE,
    &crate::alum_hall::SAMPLE,
    &crate::glass_hall::SAMPLE,
    &crate::glass_shop::SAMPLE,
    &crate::copper_hall::SAMPLE,
    &crate::pcb_hall::SAMPLE,
    &crate::cement_shop::SAMPLE,
];

impl Sample {
    /// 照着搭的图纸。
    pub fn print(&self) -> &'static HallPrint {
        let print = HALL_PRINTS.iter().find(|p| p.id == self.print);
        print.expect("样板写了没有的图纸")
    }

    fn at(&self, cell: Cell) -> BlockPos {
        off(self.origin, cell)
    }
}

mod served;
pub(crate) use served::park as park_served;
pub use served::park_named;

#[cfg(test)]
mod tests;
