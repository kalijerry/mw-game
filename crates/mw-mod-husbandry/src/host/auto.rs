//! 畜栏自动化的规则面：饲料机给饲槽续料，收集器把暂存产出运走。
//! 容器读写归宿主：宿主找到紧挨着这两种方块的箱子，扣到料、放得下货才回来改畜栏。

use super::{HusbandryHost, PastureHost, PenPos};
use crate::pasture::{FODDER, FODDER_UNIT_MICRO};
use crate::pasture_quality::RICH;

/// 饲料机方块：贴着饲槽放，从自己旁边的箱子取料。
pub const FEEDER_BLOCK: &str = "base:feeder_t1";
/// 产物收集器方块：贴着饲槽放，把产出放进自己旁边的箱子。
pub const COLLECTOR_BLOCK: &str = "base:collector_t1";
/// 配合饲料物品键。
pub const FEED_MIX_ITEM: &str = "feed_mix";
/// 一份配合饲料顶几份普通饲料（暂定）。
pub const FEED_MIX_UNITS: u32 = 3;

impl HusbandryHost {
    /// 栏里有牲畜且饲槽余量不足一份。
    pub fn hungry(&self, pos: PenPos) -> bool {
        self.pasture().pen(pos).is_some_and(|e| {
            e.pen.occupied() > 0 && e.trough.0.get(FODDER).copied().unwrap_or(0) < FODDER_UNIT_MICRO
        })
    }

    /// 记下配合饲料的余量，产出与育种按它加成。
    fn enrich(&mut self, pos: PenPos) {
        let trough = &mut self.sys.pasture_mut().ensure(pos).trough;
        *trough.0.entry(RICH.into()).or_default() += FODDER_UNIT_MICRO * FEED_MIX_UNITS;
    }

    /// 把一份配合饲料添进饲槽，同样不开始繁殖。
    pub fn stock_mix(&mut self, pos: PenPos) {
        self.enrich(pos);
        self.stock_feed(pos, FEED_MIX_UNITS);
    }

    /// 只往饲槽里添 `units` 份饲料；不替玩家开始繁殖，下一步推进时被吃掉。
    pub fn stock_feed(&mut self, pos: PenPos, units: u32) {
        let trough = &mut self.sys.pasture_mut().ensure(pos).trough;
        *trough.0.entry(FODDER.into()).or_default() += FODDER_UNIT_MICRO * units;
    }

    /// 放入一份配合饲料；调用方已经扣掉它。
    pub fn feed_mixed(&mut self, pos: PenPos, now: u64, host: &mut dyn PastureHost) {
        self.enrich(pos);
        for _ in 0..FEED_MIX_UNITS {
            self.sys.pasture_mut().add_fodder(pos, now, host);
        }
    }

    /// 暂存产出，按物品键有序。
    pub fn produced(&self, pos: PenPos) -> Vec<(String, u32)> {
        let entry = self.pasture().pen(pos);
        entry.map_or_else(Vec::new, |e| {
            e.produced.iter().map(|(k, n)| (k.clone(), *n)).collect()
        })
    }

    /// 宿主已把这一种产出放进箱子。
    pub fn shipped(&mut self, pos: PenPos, item: &str) {
        if let Some(e) = self.sys.pasture_mut().pens.get_mut(&pos) {
            e.produced.remove(item);
        }
    }
}
