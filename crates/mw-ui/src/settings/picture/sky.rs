//! 天文天空仅改变绘制效果，不参与逻辑时间与世界天气计算。
use crate::settings::Settings;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkyDisc {
    Square,
    Round,
    #[default]
    Apparent,
}

/// 空值跟随档位，数值项为百分比。重置仅恢复该页。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkyPrefs {
    pub enabled: Option<bool>,
    pub disc: SkyDisc,
    pub stars: u8,
    pub twinkle: u8,
    pub galaxy: u8,
    pub twilight: u16,
}

impl Default for SkyPrefs {
    fn default() -> Self {
        Self {
            enabled: None,
            disc: SkyDisc::Apparent,
            stars: 100,
            twinkle: 65,
            galaxy: 100,
            twilight: 150,
        }
    }
}

impl SkyPrefs {
    pub(in crate::settings) fn clamp(&mut self) {
        self.stars = self.stars.min(200);
        self.twinkle = self.twinkle.min(100);
        self.galaxy = self.galaxy.min(200);
        self.twilight = self.twilight.clamp(100, 300);
    }
}

impl Settings {
    /// 防晕模式只抑制星点闪烁，保留存盘参数，退出后恢复。
    pub fn shown_sky(&self) -> SkyPrefs {
        let mut shown = self.sky;
        if self.accessibility.comfort {
            shown.twinkle = 0;
        }
        shown
    }
}
