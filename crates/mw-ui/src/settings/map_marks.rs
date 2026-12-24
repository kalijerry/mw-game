//! 地图上画哪几类标记（敌怪、动物、村民、玩家、掉落物、其他实体）和怎么画（头像、名字）。
//! 分别开关；默认只有名字关着。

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
    /// 地上的掉落物。
    Item,
    /// 船、车、飞着的箭等其他实体。
    Other,
    /// 生物画成头像，关掉则画圆点。
    Heads,
    /// 标记下面写名字。
    Names,
}

/// 各类标记开着没有。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapMarks {
    hostile: bool,
    animal: bool,
    villager: bool,
    player: bool,
    item: bool,
    other: bool,
    heads: bool,
    names: bool,
}

impl Default for MapMarks {
    fn default() -> Self {
        Self {
            hostile: true,
            animal: true,
            villager: true,
            player: true,
            item: true,
            other: true,
            heads: true,
            names: false,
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
            MapMark::Item => self.item,
            MapMark::Other => self.other,
            MapMark::Heads => self.heads,
            MapMark::Names => self.names,
        }
    }

    /// 翻转一类的开关。
    pub fn flip(&mut self, mark: MapMark) {
        let on = match mark {
            MapMark::Hostile => &mut self.hostile,
            MapMark::Animal => &mut self.animal,
            MapMark::Villager => &mut self.villager,
            MapMark::Player => &mut self.player,
            MapMark::Item => &mut self.item,
            MapMark::Other => &mut self.other,
            MapMark::Heads => &mut self.heads,
            MapMark::Names => &mut self.names,
        };
        *on = !*on;
    }
}
