//! 切场景按键提示的三档。存盘用名字；认不出的名字按默认。

use serde::{Deserialize, Serialize};

/// 切场景时多久提示一次按键。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum SceneHintMode {
    /// 不提示。
    Off,
    /// 本次游戏里每个场景只提示一次。
    #[default]
    Once,
    /// 每次切换都提示。
    Every,
}

impl SceneHintMode {
    /// 设置页里从左到右的顺序。
    pub const ALL: [Self; 3] = [Self::Every, Self::Once, Self::Off];

    /// 界面标签键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Every => "settings.val.scene_hints_every",
            Self::Once => "settings.val.scene_hints_once",
            Self::Off => "settings.val.scene_hints_off",
        }
    }

    /// 在 [`Self::ALL`] 里的位置，换算成 0 到 1。
    pub(super) fn fraction(self) -> f32 {
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(1);
        at as f32 / (Self::ALL.len() - 1) as f32
    }

    pub(super) fn at(fraction: f32) -> Self {
        let last = Self::ALL.len() - 1;
        Self::ALL[((fraction * last as f32).round() as usize).min(last)]
    }
}

impl From<String> for SceneHintMode {
    fn from(name: String) -> Self {
        match name.as_str() {
            "off" => Self::Off,
            "every" => Self::Every,
            _ => Self::Once,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Field, Settings};
    use super::*;

    #[test]
    fn every_mode_survives_the_slider_and_the_file() {
        for mode in SceneHintMode::ALL {
            let mut s = Settings {
                scene_hints: mode,
                ..Settings::default()
            };
            let saved = Settings::from_json(&s.to_json()).unwrap();
            assert_eq!(saved.scene_hints, mode);
            let t = s.fraction(Field::SceneHints);
            s.scene_hints = SceneHintMode::default();
            s.set_fraction(Field::SceneHints, t);
            assert_eq!(s.scene_hints, mode);
        }
        let s = Settings::from_json("{}").unwrap();
        assert_eq!(s.scene_hints, SceneHintMode::Once);
    }
}
