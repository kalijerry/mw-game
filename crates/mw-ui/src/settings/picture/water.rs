//! 随光影包保存的水体参数。各项相对该水域本身的波谱与水色调节。
use serde::{Deserialize, Serialize};

/// 影视水面设置。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterPrefs {
    /// 掠射角求交。
    pub parallax: bool,
    /// 海、湖、河。每行依次为波高、风速占比、浪尖、波长、涟漪、白沫、吸收、散射。
    pub profiles: [[f32; 8]; 3],
}

impl Default for WaterPrefs {
    fn default() -> Self {
        Self {
            parallax: true,
            profiles: [[1.; 8]; 3],
        }
    }
}

impl WaterPrefs {
    /// 零波长无法取样，吸收、散射同时归零会使水下积分失去分母。
    pub const MIN: [f32; 8] = [0., 0., 0., 0.5, 0., 0., 0.1, 0.1];

    pub(crate) fn clamp(&mut self) {
        for row in &mut self.profiles {
            for (value, lo) in row.iter_mut().zip(Self::MIN) {
                *value = if value.is_finite() {
                    value.clamp(lo, 2.)
                } else {
                    1.
                };
            }
        }
    }
}
