//! 纯底座炼药锅（`base:cauldron`）规则：水/熔岩/细雪/药水、桶瓶互转、灭火、漂洗、滴水石承接与浸箭。

use crate::brewing_recipes::BrewBottle;
mod codec;
pub use codec::washed_key;

/// 炼药锅最大液面层数。
pub const MAX_CAULDRON_LEVEL: u8 = 3;
/// 上方滴水石滴满一层水所需的游戏毫秒（确定性节奏）。
pub const DRIP_WATER_MS: u32 = 60_000;
/// 上方滴水石滴满熔岩所需的游戏毫秒。
pub const DRIP_LAVA_MS: u32 = 120_000;
/// 每层药水最多可浸渍的普通箭支数。
pub const ARROWS_PER_LEVEL: u32 = 16;

/// 上方滴水石类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DripSource {
    /// 无滴水石。
    None,
    /// 滴落水滴。
    Water,
    /// 滴落熔岩。
    Lava,
}

/// 炼药锅内盛放物。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CauldronContents {
    /// 空锅。
    #[default]
    Empty,
    /// 水（1..=3 层）。
    Water {
        /// 当前液面层数。
        level: u8,
    },
    /// 满锅熔岩。
    Lava,
    /// 细雪（1..=3 层）。
    PowderSnow {
        /// 当前层数。
        level: u8,
    },
    /// 药水（1..=3 层），用于浸渍普通箭得到药箭。
    Potion {
        /// 瓶装药水规格。
        spec: BrewBottle,
        /// 当前液面层数。
        level: u8,
    },
}

/// 炼药锅单格权威状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cauldron {
    /// 当前盛放内容。
    pub contents: CauldronContents,
    /// 滴水石累计毫秒数。
    pub drip_acc_ms: u32,
}

impl Cauldron {
    /// 构造空锅。
    pub fn new() -> Self {
        Self::default()
    }

    /// 比较器信号（0..=3）。
    pub const fn comparator_signal(&self) -> u8 {
        match self.contents {
            CauldronContents::Empty => 0,
            CauldronContents::Water { level }
            | CauldronContents::PowderSnow { level }
            | CauldronContents::Potion { level, .. } => level,
            CauldronContents::Lava => MAX_CAULDRON_LEVEL,
        }
    }

    /// 使用桶类物品交互，成功时返回交换后的物品短键。
    pub fn use_bucket(&mut self, item_key: &str) -> Option<&'static str> {
        let k = item_key.strip_prefix("base:").unwrap_or(item_key);
        match (self.contents, k) {
            (_, "bucket_water") => {
                self.contents = CauldronContents::Water {
                    level: MAX_CAULDRON_LEVEL,
                };
                self.drip_acc_ms = 0;
                Some("bucket")
            }
            (_, "bucket_lava") => {
                self.contents = CauldronContents::Lava;
                self.drip_acc_ms = 0;
                Some("bucket")
            }
            (_, "powder_snow_bucket") => {
                self.contents = CauldronContents::PowderSnow {
                    level: MAX_CAULDRON_LEVEL,
                };
                self.drip_acc_ms = 0;
                Some("bucket")
            }
            (
                CauldronContents::Water {
                    level: MAX_CAULDRON_LEVEL,
                },
                "bucket",
            ) => {
                self.contents = CauldronContents::Empty;
                Some("bucket_water")
            }
            (CauldronContents::Lava, "bucket") => {
                self.contents = CauldronContents::Empty;
                Some("bucket_lava")
            }
            (
                CauldronContents::PowderSnow {
                    level: MAX_CAULDRON_LEVEL,
                },
                "bucket",
            ) => {
                self.contents = CauldronContents::Empty;
                Some("powder_snow_bucket")
            }
            _ => None,
        }
    }

    /// 使用空玻璃瓶从锅中盛取水或药水。
    pub fn fill_bottle(&mut self) -> Option<BrewBottle> {
        match self.contents {
            CauldronContents::Water { level } if level > 0 => {
                self.contents = if level == 1 {
                    CauldronContents::Empty
                } else {
                    CauldronContents::Water { level: level - 1 }
                };
                Some(BrewBottle::Water)
            }
            CauldronContents::Potion { spec, level } if level > 0 => {
                self.contents = if level == 1 {
                    CauldronContents::Empty
                } else {
                    CauldronContents::Potion {
                        spec,
                        level: level - 1,
                    }
                };
                Some(spec)
            }
            _ => None,
        }
    }

    /// 将一瓶水或药水倒入锅中（返还空玻璃瓶）。
    pub fn pour_bottle(&mut self, bottle: BrewBottle) -> bool {
        match (self.contents, bottle) {
            (CauldronContents::Empty, BrewBottle::Water) => {
                self.contents = CauldronContents::Water { level: 1 };
                true
            }
            (CauldronContents::Water { level }, BrewBottle::Water)
                if level < MAX_CAULDRON_LEVEL =>
            {
                self.contents = CauldronContents::Water { level: level + 1 };
                true
            }
            (CauldronContents::Empty, spec @ BrewBottle::Potion { .. }) => {
                self.contents = CauldronContents::Potion { spec, level: 1 };
                true
            }
            (CauldronContents::Potion { spec: cur, level }, spec @ BrewBottle::Potion { .. })
                if cur == spec && level < MAX_CAULDRON_LEVEL =>
            {
                self.contents = CauldronContents::Potion {
                    spec,
                    level: level + 1,
                };
                true
            }
            _ => false,
        }
    }

    /// 扑灭实体火焰，消耗 1 层水。
    pub fn extinguish_fire(&mut self) -> bool {
        if let CauldronContents::Water { level } = self.contents {
            if level > 0 {
                self.contents = if level == 1 {
                    CauldronContents::Empty
                } else {
                    CauldronContents::Water { level: level - 1 }
                };
                return true;
            }
        }
        false
    }

    /// 漂洗染色护甲或旗帜（去掉 `_dyed` 或 `_color` 染色后缀），消耗 1 层水。
    pub fn wash_item(&mut self, key: &str) -> Option<String> {
        let cleaned = washed_key(key)?;
        if !self.extinguish_fire() {
            return None;
        }
        Some(cleaned)
    }

    /// 浸渍最多 `count` 支普通箭，返回 `(实际浸渍数量, 药水规格)`。
    pub fn tip_arrows(&mut self, arrow_key: &str, count: u32) -> Option<(u32, BrewBottle)> {
        let k = arrow_key.strip_prefix("base:").unwrap_or(arrow_key);
        if !matches!(k, "arrow_flint" | "arrow_bronze" | "arrow_steel" | "arrow") || count == 0 {
            return None;
        }
        let CauldronContents::Potion { spec, level } = self.contents else {
            return None;
        };
        let cap = u32::from(level) * ARROWS_PER_LEVEL;
        let dipped = count.min(cap);
        let used_levels = dipped.div_ceil(ARROWS_PER_LEVEL) as u8;
        self.contents = if used_levels >= level {
            CauldronContents::Empty
        } else {
            CauldronContents::Potion {
                spec,
                level: level - used_levels,
            }
        };
        Some((dipped, spec))
    }

    /// 推进滴水石滴落计时；返回本拍是否产生了液面变化。
    pub fn drip_tick(&mut self, dt_ms: u32, source: DripSource) -> bool {
        match (source, self.contents) {
            (DripSource::Water, CauldronContents::Empty) => {
                self.drip_acc_ms = self.drip_acc_ms.saturating_add(dt_ms);
                if self.drip_acc_ms >= DRIP_WATER_MS {
                    self.drip_acc_ms = 0;
                    self.contents = CauldronContents::Water { level: 1 };
                    return true;
                }
            }
            (DripSource::Water, CauldronContents::Water { level })
                if level < MAX_CAULDRON_LEVEL =>
            {
                self.drip_acc_ms = self.drip_acc_ms.saturating_add(dt_ms);
                if self.drip_acc_ms >= DRIP_WATER_MS {
                    self.drip_acc_ms = 0;
                    self.contents = CauldronContents::Water { level: level + 1 };
                    return true;
                }
            }
            (DripSource::Lava, CauldronContents::Empty) => {
                self.drip_acc_ms = self.drip_acc_ms.saturating_add(dt_ms);
                if self.drip_acc_ms >= DRIP_LAVA_MS {
                    self.drip_acc_ms = 0;
                    self.contents = CauldronContents::Lava;
                    return true;
                }
            }
            _ => self.drip_acc_ms = 0,
        }
        false
    }
}
