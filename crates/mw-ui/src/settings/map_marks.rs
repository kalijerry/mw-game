//! 地图上画哪几类标记：敌怪、动物、村民、其他玩家，分别开关，默认全开。

use serde::{Deserialize, Serialize};

/// 地图标记的类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapMark {
    /// 敌怪。
    Hostile,
    /// 动物。
    Animal,
    /// 村民。
    Villager,
    /// 联机时的其他玩家。
    Player,
}

/// 各类标记开着没有。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapMarks {
    hostile: bool,
    animal: bool,
    villager: bool,
    player: bool,
}

impl Default for MapMarks {
    fn default() -> Self {
        Self {
            hostile: true,
            animal: true,
            villager: true,
            player: true,
        }
    }
}

impl MapMarks {
    /// 这一类画不画。
    pub fn shows(&self, mark: MapMark) -> bool {
        match mark {
            MapMark::Hostile => self.hostile,
            MapMark::Animal => self.animal,
            MapMark::Villager => self.villager,
            MapMark::Player => self.player,
        }
    }

    /// 翻转一类的开关。
    pub fn flip(&mut self, mark: MapMark) {
        let on = match mark {
            MapMark::Hostile => &mut self.hostile,
            MapMark::Animal => &mut self.animal,
            MapMark::Villager => &mut self.villager,
            MapMark::Player => &mut self.player,
        };
        *on = !*on;
    }
}
