//! 光影档位。存盘用名字，以后加档位不影响已有选择；认不出的名字按最低档。

use serde::{Deserialize, Serialize};

/// 光影档位，只列已经做好的。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum ShaderTier {
    /// 最低：顶点光照、环境遮蔽和雾。别的档启用不了时用它兜底。
    #[default]
    Basic,
    /// 天空、雾色和材质同最高档，取样最少，水面只映天空，给入门显卡和核显。
    Low,
    /// 标准：天空、雾和材质同最高档，不追踪光线，倒影只有天空和水边的景物。
    Medium,
    /// 和最高档同一套画法，取样少一半左右。没有多重采样，锯齿交给时域抗锯齿。
    High,
    /// 画质优先。没有多重采样，锯齿交给时域抗锯齿。
    Top,
    /// 影视拍摄：独立于五档日常基准，承接新增电影级效果。
    Cinema,
}

impl ShaderTier {
    /// 设置页里从左到右的顺序。
    pub const ALL: [Self; 6] = [
        Self::Basic,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Top,
        Self::Cinema,
    ];

    /// 界面标签键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Basic => "settings.val.shaders_basic",
            Self::Low => "settings.val.shaders_low",
            Self::Medium => "settings.val.shaders_medium",
            Self::High => "settings.val.shaders_high",
            Self::Top => "settings.val.shaders_top",
            Self::Cinema => "settings.val.shaders_cinema",
        }
    }

    /// 没有多重采样，锯齿要靠时域抗锯齿。
    pub fn needs_smoothing(self) -> bool {
        self != Self::Basic
    }

    /// 在 [`Self::ALL`] 里的位置，换算成 0 到 1。
    pub(super) fn fraction(self) -> f32 {
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        at as f32 / (Self::ALL.len() - 1) as f32
    }

    pub(super) fn at(fraction: f32) -> Self {
        let last = Self::ALL.len() - 1;
        Self::ALL[((fraction * last as f32).round() as usize).min(last)]
    }
}

impl From<String> for ShaderTier {
    fn from(name: String) -> Self {
        match name.as_str() {
            "low" => Self::Low,
            "medium" => Self::Medium,
            "high" => Self::High,
            "top" => Self::Top,
            "cinema" => Self::Cinema,
            _ => Self::Basic,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Field, Settings};
    use super::*;

    #[test]
    fn every_tier_survives_the_slider_and_the_file() {
        for tier in ShaderTier::ALL {
            let mut s = Settings {
                shaders: tier,
                ..Settings::default()
            };
            let t = s.fraction(Field::Shaders);
            let saved = Settings::from_json(&s.to_json()).unwrap();
            assert_eq!(saved.shaders, tier);
            let smooth = tier != ShaderTier::Basic;
            assert_eq!(saved.upscale.temporal(), smooth, "读档后就要对");
            s.shaders = ShaderTier::default();
            s.set_fraction(Field::Shaders, t);
            assert_eq!(s.shaders, tier);
            assert_eq!(s.upscale.temporal(), smooth);
        }
    }

    #[test]
    fn files_use_names_and_unknown_names_mean_the_lowest() {
        let s = Settings::from_json(r#"{"shaders": "high"}"#).unwrap();
        assert_eq!(s.shaders, ShaderTier::High);
        let s = Settings::from_json(r#"{"shaders": "top"}"#).unwrap();
        assert_eq!(s.shaders, ShaderTier::Top);
        let s = Settings::from_json(r#"{"shaders": "cinema"}"#).unwrap();
        assert_eq!(s.shaders, ShaderTier::Cinema);
        let s = Settings::from_json(r#"{"shaders": "later", "fov": 90}"#).unwrap();
        assert_eq!((s.shaders, s.fov), (ShaderTier::Basic, 90.));
    }
}
