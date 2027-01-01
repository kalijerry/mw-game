//! 材质偏好独立于资源包。未指定启用状态时跟随当前预设。
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaterialPrefs {
    /// None 随档，Some 则强制开或关。
    pub enabled: Option<bool>,
    pub normals: f32,
    pub metals: f32,
    pub scatter: f32,
    pub parallax: bool,
    pub wetness: f32,
    pub pools: f32,
    pub ripples: f32,
    pub soak_seconds: f32,
    pub dry_seconds: f32,
    pub glass_mode: Option<u8>,
    pub glass_reflection: f32,
    pub glass_focus: f32,
    pub ice_focus: f32,
}

impl Default for MaterialPrefs {
    fn default() -> Self {
        Self {
            enabled: None,
            normals: 0.65,
            metals: 0.85,
            scatter: 0.6,
            parallax: true,
            wetness: 1.,
            pools: 0.65,
            ripples: 1.,
            soak_seconds: 8.,
            dry_seconds: 60.,
            glass_mode: None,
            glass_reflection: 0.04,
            glass_focus: 0.65,
            ice_focus: 0.8,
        }
    }
}

impl MaterialPrefs {
    pub fn clamp(&mut self) {
        let d = Self::default();
        self.glass_mode = self.glass_mode.filter(|n| *n <= 2);
        let limit = |v: f32, fallback: f32, lo, hi| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fallback
            }
        };
        self.glass_reflection = limit(self.glass_reflection, d.glass_reflection, 0., 1.);
        self.glass_focus = limit(self.glass_focus, d.glass_focus, 0., 2.);
        self.ice_focus = limit(self.ice_focus, d.ice_focus, 0., 2.);
        self.normals = limit(self.normals, d.normals, 0., 1.);
        self.metals = limit(self.metals, d.metals, 0., 1.);
        self.scatter = limit(self.scatter, d.scatter, 0., 1.);
        self.wetness = limit(self.wetness, d.wetness, 0., 1.);
        self.pools = limit(self.pools, d.pools, 0., 1.);
        self.ripples = limit(self.ripples, d.ripples, 0., 2.);
        self.soak_seconds = limit(self.soak_seconds, d.soak_seconds, 1., 60.);
        self.dry_seconds = limit(self.dry_seconds, d.dry_seconds, 1., 300.);
    }
}
