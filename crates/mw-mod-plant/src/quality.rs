//! 各间厂房的空气和过滤单元供电状态，给墙上的指示灯和过滤单元用。

use mw_plant_line::TICK_MS;
use mw_world::BlockPos;

use crate::hall::Hall;
use crate::site::PlantSite;

impl Hall {
    /// 洁净度到没到开工要求；漏着、还没成形的为 `None`。
    fn clean(&self) -> Option<bool> {
        let formed = self.formed.is_some();
        formed.then(|| self.air.percent() >= self.required)
    }

    /// 沿用最近一次过滤供电与洁净度读数，估计厂房跌破开工线的游戏时间。
    pub(crate) fn filter_outage_ms(&self, checking: bool, elapsed_in_tick: u64) -> Option<u64> {
        let assessment = self.assessment.as_ref()?;
        if checking
            || self.formed.is_none()
            || self.yields_to.is_some()
            || !assessment.missing.is_empty()
            || self.power.is_none()
            || self.filtering()
        {
            return None;
        }
        let ms = self.air.unpowered_ms_until_below(self.required)?;
        // 开工线在每刻推进洁净度后检查，扣去当前刻里已经过去的时间。
        Some(ms.div_ceil(TICK_MS) * TICK_MS - elapsed_in_tick)
    }

    /// 过滤单元是否在运转：厂房成形且上一刻实得电力足够带动过滤。
    fn filtering(&self) -> bool {
        let draw = self.filter_draw();
        self.formed.is_some() && self.power.is_some_and(|p| p >= draw && p > 0)
    }
}

impl PlantSite {
    /// 每个终端和它那间厂房的洁净度到没到开工要求；漏着、还没成形的为 `None`。按终端位置排。
    pub fn airs(&self) -> impl Iterator<Item = (BlockPos, Option<bool>)> + '_ {
        self.halls.iter().map(|(&pos, hall)| (pos, hall.clean()))
    }

    /// 每个终端和它那间厂房的过滤单元是否在运转（成形且供电足够）。按终端位置排。
    pub fn filters_on(&self) -> impl Iterator<Item = (BlockPos, bool)> + '_ {
        self.halls
            .iter()
            .map(|(&pos, hall)| (pos, hall.filtering()))
    }
}
