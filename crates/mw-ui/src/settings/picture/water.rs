//! 随光影包保存的水体参数。各项相对该水域本身的波谱与水色调节。
use serde::{Deserialize, Serialize};

/// 影视水面设置。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterPrefs {
    /// 掠射角求交。
    pub parallax: bool,
    /// 水光学只在影视水面生效。
    pub optics: WaterOpticsPrefs,
    /// 海、湖、河。每行依次为波高、风速占比、浪尖、波长、涟漪、白沫、吸收、散射。
    pub profiles: [[f32; 8]; 3],
}

impl Default for WaterPrefs {
    fn default() -> Self {
        Self {
            parallax: true,
            optics: WaterOpticsPrefs::default(),
            profiles: [[1.; 8]; 3],
        }
    }
}

impl WaterPrefs {
    /// 零波长无法取样，吸收、散射同时归零会使水下积分失去分母。
    pub const MIN: [f32; 8] = [0., 0., 0., 0.5, 0., 0., 0.1, 0.1];

    pub(crate) fn clamp(&mut self) {
        let r = self.optics.range;
        self.optics.range = if r.is_finite() {
            r.clamp(8., 96.)
        } else {
            WaterOpticsPrefs::default().range
        };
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

/// 水光学分项与近处的作用距离，按光影包保存。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterOpticsPrefs {
    /// 水面折射追踪。
    pub refraction: bool,
    /// 光影弯折。
    pub bending: bool,
    /// 日月焦散。
    pub sun: bool,
    /// 焦散色散。
    pub dispersion: bool,
    /// 灯光入水。
    pub from_above: bool,
    /// 水下灯反投。
    pub from_below: bool,
    /// 水中聚光束。
    pub beams: bool,
    /// 积水反光。
    pub puddles: bool,
    /// 作用半径，单位为格。
    pub range: f32,
}

impl Default for WaterOpticsPrefs {
    fn default() -> Self {
        Self {
            refraction: true,
            bending: true,
            sun: true,
            dispersion: true,
            from_above: true,
            from_below: true,
            beams: true,
            puddles: true,
            range: 40.,
        }
    }
}
