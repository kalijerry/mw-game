//! 局部灯影只保存玩家选择，档位与防晕覆盖在绘制时生效。
use crate::settings::Settings;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LampPrefs {
    pub enabled: Option<bool>,
    pub shapes: bool,
    pub saturation: u8,
    pub receivers: bool,
    pub mask: bool,
    pub flicker: u8,
    pub sparks: u8,
}

impl Default for LampPrefs {
    fn default() -> Self {
        Self {
            enabled: None,
            shapes: true,
            saturation: 100,
            receivers: true,
            mask: true,
            flicker: 40,
            sparks: 4,
        }
    }
}

impl LampPrefs {
    pub(in crate::settings) fn clamp(&mut self) {
        self.saturation = self.saturation.min(200);
        self.flicker = self.flicker.min(100);
        self.sparks = self.sparks.min(8);
    }
}

impl Settings {
    /// 防晕模式临时压掉火光摇曳与烟花打光。
    pub fn shown_lamps(&self) -> LampPrefs {
        let mut p = self.lamps;
        if self.accessibility.comfort {
            p.flicker = 0;
            p.sparks = 0;
        }
        p
    }
}
