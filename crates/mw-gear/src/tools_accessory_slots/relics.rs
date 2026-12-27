//! 遗物的代价：分级的戒指和腰带给一项好处，同时扣另一项。
//!
//! 速度和挖掘的代价是少这么多百分比，坠落的代价是多受这么多百分比的伤。

use super::{Loadout, CLASS_DIG, CLASS_FALL, CLASS_SPEED};

/// 一件饰品的代价：（扣在哪个效果类上，百分比）。没有代价的返回 `None`。
pub fn drawback(id: &str) -> Option<(&'static str, u32)> {
    let key = id.strip_prefix("base:trinket_")?;
    let (kind, level) = key.rsplit_once('_')?;
    let level = match level {
        "1" => 0,
        "2" => 1,
        "3" => 2,
        _ => return None,
    };
    let (class, pct) = match kind {
        "magnet_ring" => (CLASS_DIG, [3, 5, 8]),
        "swift_belt" => (CLASS_FALL, [10, 15, 20]),
        "miner_ring" => (CLASS_SPEED, [3, 5, 8]),
        _ => return None,
    };
    Some((class, pct[level]))
}

impl Loadout {
    /// 身上所有饰品在某一类上的代价，同类只算最重的一件。
    pub(super) fn cost(&self, class: &str) -> u32 {
        self.all()
            .filter_map(|t| drawback(&t.id))
            .filter(|(c, _)| *c == class)
            .map(|(_, pct)| pct)
            .max()
            .unwrap_or(0)
    }
}
