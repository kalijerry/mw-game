//! 立体探索高度带清单与探索图鉴发现闭环。
//!
//! 区别于磁盘 WAL 日志 `mw-journal`，本模块记录玩家在四个纵向生态带（深层洞穴、
//! 水下海藻/海洋生物、地表群系、云上浮空岛）中发现的地貌、生物、载具与首领，
//! 并幂等解锁关联配方与进度统计。

use mw_world::Coord;
use std::collections::BTreeSet;

/// 四个纵向探索高度带。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BiomeBand {
    /// 深层熔岩与发光洞穴。
    DeepCavern,
    /// 水下海藻林与海洋生物层。
    UnderwaterKelp,
    /// 地表森林、河流与村落。
    SurfaceWilds,
    /// 云层之上的浮空岛屿。
    SkyIslands,
}

impl BiomeBand {
    /// 稳定标识键。
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::DeepCavern => "band.deep_cavern",
            Self::UnderwaterKelp => "band.underwater_kelp",
            Self::SurfaceWilds => "band.surface_wilds",
            Self::SkyIslands => "band.sky_islands",
        }
    }

    /// 推荐的光照、雾距与环境氛围参数。
    #[must_use]
    pub const fn atmosphere(self) -> BandAtmosphere {
        match self {
            Self::DeepCavern => BandAtmosphere {
                fog_density: 0.022,
                ambient_warmth: 0.85,
                hint: "深层岩腔：备好光源与锚绳",
            },
            Self::UnderwaterKelp => BandAtmosphere {
                fog_density: 0.038,
                ambient_warmth: 0.25,
                hint: "海藻水域：注意氧气与潜艇舱口",
            },
            Self::SurfaceWilds => BandAtmosphere {
                fog_density: 0.008,
                ambient_warmth: 0.55,
                hint: "地表生态：适合建造、伐木与航行",
            },
            Self::SkyIslands => BandAtmosphere {
                fog_density: 0.005,
                ambient_warmth: 0.45,
                hint: "云上浮岛：建议使用热气球、飞艇或飞机",
            },
        }
    }
}

/// 高度带氛围建议。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandAtmosphere {
    /// 建议雾密度。
    pub fog_density: f32,
    /// 色温倾向（`0.0` 冷青，`1.0` 暖橙）。
    pub ambient_warmth: f32,
    /// 探索提示。
    pub hint: &'static str,
}

/// 根据 64 位世界高度 `y` 与当地水位划分纵向探索高度带。
#[must_use]
pub fn band_at_y(y: Coord, water_level: Coord, in_water: bool) -> BiomeBand {
    if y >= water_level.saturating_add(96) {
        BiomeBand::SkyIslands
    } else if in_water && y < water_level {
        BiomeBand::UnderwaterKelp
    } else if y <= water_level.saturating_sub(36) {
        BiomeBand::DeepCavern
    } else {
        BiomeBand::SurfaceWilds
    }
}

/// 探索图鉴发现类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoveryKind {
    /// 地貌或高度带。
    Biome,
    /// 野生或水生生物。
    Fauna,
    /// 载具蓝图或实机试乘。
    Craft,
    /// 首领遭遇或击败。
    Boss,
    /// 解锁配方。
    Recipe,
}

/// 探索图鉴进度摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscoveryProgress {
    /// 已发现条目总数。
    pub discovered: usize,
    /// 已解锁配方总数。
    pub unlocked_recipes: usize,
}

/// 探索图鉴状态（幂等、可序列化为稳定行文本）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscoveryLog {
    entries: BTreeSet<String>,
    recipes: BTreeSet<String>,
}

impl DiscoveryLog {
    /// 记录一次发现并自动解锁关联配方；首次发现返回 `true`。
    pub fn record(&mut self, entry_id: &str, unlock_recipes: &[&str]) -> bool {
        let is_new = self.entries.insert(entry_id.to_owned());
        for &recipe in unlock_recipes {
            self.recipes.insert(recipe.to_owned());
        }
        is_new
    }

    /// 是否已发现指定条目。
    #[must_use]
    pub fn has_entry(&self, entry_id: &str) -> bool {
        self.entries.contains(entry_id)
    }

    /// 是否已解锁指定配方。
    #[must_use]
    pub fn has_recipe(&self, recipe_id: &str) -> bool {
        self.recipes.contains(recipe_id)
    }

    /// 当前图鉴进度。
    #[must_use]
    pub fn progress(&self) -> DiscoveryProgress {
        DiscoveryProgress {
            discovered: self.entries.len(),
            unlocked_recipes: self.recipes.len(),
        }
    }

    /// 导出为确定性多行文本（便于存档）。
    #[must_use]
    pub fn encode(&self) -> String {
        let mut lines = Vec::with_capacity(self.entries.len() + self.recipes.len());
        for e in &self.entries {
            lines.push(format!("E:{e}"));
        }
        for r in &self.recipes {
            lines.push(format!("R:{r}"));
        }
        lines.join("\n")
    }

    /// 从文本恢复图鉴状态。
    #[must_use]
    pub fn decode(text: &str) -> Self {
        let mut log = Self::default();
        for line in text.lines() {
            if let Some(e) = line.strip_prefix("E:") {
                if !e.is_empty() {
                    log.entries.insert(e.to_owned());
                }
            } else if let Some(r) = line.strip_prefix("R:") {
                if !r.is_empty() {
                    log.recipes.insert(r.to_owned());
                }
            }
        }
        log
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_classification_covers_vertical_layers() {
        assert_eq!(band_at_y(10, 64, false), BiomeBand::DeepCavern);
        assert_eq!(band_at_y(40, 64, true), BiomeBand::UnderwaterKelp);
        assert_eq!(band_at_y(70, 64, false), BiomeBand::SurfaceWilds);
        assert_eq!(band_at_y(180, 64, false), BiomeBand::SkyIslands);
        assert!(!BiomeBand::SkyIslands.atmosphere().hint.is_empty());
    }

    #[test]
    fn discovery_log_unlocks_recipes_and_roundtrips() {
        let mut log = DiscoveryLog::default();
        assert!(log.record("band.underwater_kelp", &["vehicle_kit_submarine"]));
        assert!(!log.record("band.underwater_kelp", &["vehicle_kit_submarine"]));
        assert!(log.record("boss.deep_warden", &["trophy_warden"]));
        assert!(log.has_recipe("vehicle_kit_submarine"));
        assert_eq!(
            log.progress(),
            DiscoveryProgress {
                discovered: 2,
                unlocked_recipes: 2
            }
        );

        let encoded = log.encode();
        let restored = DiscoveryLog::decode(&encoded);
        assert_eq!(restored, log);
    }
}
