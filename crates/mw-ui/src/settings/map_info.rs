//! 小地图下方信息栏显示哪几行。默认只显示坐标。

use serde::{Deserialize, Serialize};

/// 设置页里能开关的信息栏项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoField {
    /// 实时坐标。
    Coords,
    /// 生物群系名称。
    Biome,
    /// 脚下的光照等级。
    Light,
    /// 游戏时间。
    Time,
    /// 时间用 12 小时制；关掉是 24 小时制。
    Hour12,
    /// 镜头角度。
    Angle,
}

/// 信息栏设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapInfo {
    /// 坐标。
    pub coords: bool,
    /// 群系名。
    pub biome: bool,
    /// 光照等级。
    pub light: bool,
    /// 游戏时间。
    pub time: bool,
    /// 12 小时制。
    pub hour12: bool,
    /// 镜头角度。
    pub angle: bool,
}

impl Default for MapInfo {
    fn default() -> Self {
        Self {
            coords: true,
            biome: false,
            light: false,
            time: false,
            hour12: false,
            angle: false,
        }
    }
}

impl MapInfo {
    /// 这一项开着没有。
    pub fn on(&self, f: InfoField) -> bool {
        match f {
            InfoField::Coords => self.coords,
            InfoField::Biome => self.biome,
            InfoField::Light => self.light,
            InfoField::Time => self.time,
            InfoField::Hour12 => self.hour12,
            InfoField::Angle => self.angle,
        }
    }

    /// 翻转一项。
    pub fn flip(&mut self, f: InfoField) {
        let on = match f {
            InfoField::Coords => &mut self.coords,
            InfoField::Biome => &mut self.biome,
            InfoField::Light => &mut self.light,
            InfoField::Time => &mut self.time,
            InfoField::Hour12 => &mut self.hour12,
            InfoField::Angle => &mut self.angle,
        };
        *on = !*on;
    }
}
