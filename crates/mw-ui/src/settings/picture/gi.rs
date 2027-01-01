//! 内置分层光影的间接光偏好。间接光主开关沿用画质单项。
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Occlusion {
    Off,
    Screen,
    #[default]
    Horizon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GiPrefs {
    /// 随档时只在影视使用增强参数。
    pub enabled: Option<bool>,
    pub occlusion: Occlusion,
    pub samples: u8,
    pub full: bool,
    pub multi: bool,
    pub bleed: u8,
    pub denoise: bool,
}

impl Default for GiPrefs {
    fn default() -> Self {
        Self {
            enabled: None,
            occlusion: Occlusion::Horizon,
            samples: 2,
            full: false,
            multi: true,
            bleed: 100,
            denoise: true,
        }
    }
}

impl GiPrefs {
    pub fn clamp(&mut self) {
        self.samples = self.samples.clamp(1, 8);
        self.bleed = self.bleed.min(100);
    }
}
