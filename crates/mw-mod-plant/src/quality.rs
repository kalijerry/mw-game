//! 各间厂房的空气好不好，给墙上的指示灯用。

use mw_world::BlockPos;

use crate::hall::Hall;
use crate::site::PlantSite;

impl Hall {
    /// 洁净度到没到开工要求；漏着、还没成形的为 `None`。
    fn clean(&self) -> Option<bool> {
        let formed = self.formed.is_some();
        formed.then(|| self.air.percent() >= self.required)
    }
}

impl PlantSite {
    /// 每个终端和它那间厂房的洁净度到没到开工要求；漏着、还没成形的为 `None`。按终端位置排。
    pub fn airs(&self) -> impl Iterator<Item = (BlockPos, Option<bool>)> + '_ {
        self.halls.iter().map(|(&pos, hall)| (pos, hall.clean()))
    }
}
