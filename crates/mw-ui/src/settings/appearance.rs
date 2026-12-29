//! 界面风格与明暗设置。
//!
//! 遵循 ADR-0015：默认启用「暮锻曜仪」暗色「暮锻」（`Look::Dark`），内置浅色「瓷昼」
//! （`Look::Light`）与跟随系统切换，显式选择「经典」才切回复古斜面（`Look::Classic`），
//! 同时完整保持旧版设置 JSON 的反序列化向后兼容。

use super::{Field, Settings};
use crate::skin::Look;
use serde::{Deserialize, Serialize};

/// 界面外观风格档位。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiStyle {
    /// 默认档：启用「暮锻曜仪」设计系统。
    #[default]
    Auto,
    /// 显式使用「暮锻曜仪」现代界面。
    Modern,
    /// 复古浅灰斜面兼容档。
    Classic,
    /// 实验性磨砂玻璃外观，只有深色。
    Glass,
    /// 高对比度色盲友好深色主题。
    HighContrast,
}

/// 界面明暗偏好（仅作用于「暮锻曜仪」现代外观）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiBrightness {
    /// 跟随操作系统明暗主题（暗色→「暮锻」，浅色→「瓷昼」）。
    System,
    /// 浅色变体「瓷昼」。
    Light,
    /// 暗色默认「暮锻」。
    #[default]
    Dark,
}

const STYLES: [UiStyle; 5] = [
    UiStyle::Auto,
    UiStyle::Modern,
    UiStyle::Classic,
    UiStyle::Glass,
    UiStyle::HighContrast,
];
const BRIGHTNESS: [UiBrightness; 3] = [
    UiBrightness::System,
    UiBrightness::Light,
    UiBrightness::Dark,
];

/// 界面外观配置。运行期状态字段不持久化，旧设置文件缺字段时自动回落到「暮锻」暗色默认。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    /// 外观风格档位。
    pub style: UiStyle,
    /// 明暗偏好（默认暗色「暮锻」）。
    pub brightness: UiBrightness,
    /// 当前材质包声明自带现代界面。由宿主填，不存盘。
    #[serde(skip)]
    pub pack_modern: bool,
    /// 系统处于深色模式。由宿主填，不存盘。
    #[serde(skip)]
    pub system_dark: bool,
}

impl Appearance {
    fn modern(self) -> bool {
        match self.style {
            UiStyle::Auto | UiStyle::Modern => true,
            UiStyle::Classic | UiStyle::Glass | UiStyle::HighContrast => false,
        }
    }

    /// 解析当前生效的 [`Look`]。默认返回暗色「暮锻」（`Look::Dark`）。
    pub fn look(self) -> Look {
        let dark = match self.brightness {
            UiBrightness::System => self.system_dark,
            UiBrightness::Light => false,
            UiBrightness::Dark => true,
        };
        match (self.style, dark) {
            (UiStyle::Classic, _) => Look::Classic,
            (UiStyle::Glass, _) => Look::Glass,
            (UiStyle::HighContrast, _) => Look::HighContrast,
            (_, false) => Look::Light,
            (_, true) => Look::Dark,
        }
    }

    /// 滑块位置；不归这里管的字段返回 `None`。
    pub(super) fn fraction(&self, f: Field) -> Option<f32> {
        let (at, len) = match f {
            Field::UiStyle => (STYLES.iter().position(|s| *s == self.style), STYLES.len()),
            Field::UiBrightness => (
                BRIGHTNESS.iter().position(|b| *b == self.brightness),
                BRIGHTNESS.len(),
            ),
            _ => return None,
        };
        Some(at.unwrap_or(0) as f32 / (len - 1) as f32)
    }

    /// 按滑块位置写入，返回字段是否归这里管。
    pub(super) fn set_fraction(&mut self, f: Field, t: f32) -> bool {
        let pick = |len: usize| ((t * (len - 1) as f32).round() as usize).min(len - 1);
        match f {
            Field::UiStyle => self.style = STYLES[pick(STYLES.len())],
            Field::UiBrightness => self.brightness = BRIGHTNESS[pick(BRIGHTNESS.len())],
            _ => return false,
        }
        true
    }

    pub(super) fn value_text(&self, f: Field) -> Option<String> {
        let key = match f {
            Field::UiStyle => match self.style {
                UiStyle::Auto => "settings.val.ui_auto",
                UiStyle::Modern => "settings.val.ui_modern",
                UiStyle::Classic => "settings.val.ui_classic",
                UiStyle::Glass => "settings.val.ui_glass",
                UiStyle::HighContrast => "settings.val.ui_high_contrast",
            },
            Field::UiBrightness if !self.modern() => "settings.val.ui_fixed",
            Field::UiBrightness => match self.brightness {
                UiBrightness::System => "settings.val.ui_system",
                UiBrightness::Light => "settings.val.ui_light",
                UiBrightness::Dark => "settings.val.ui_dark",
            },
            _ => return None,
        };
        Some(crate::i18n::tr(key))
    }
}

impl Settings {
    /// 窗口和菜单现在该用的外观。
    pub fn look(&self) -> Look {
        self.appearance.look()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_dark_forge_and_supports_system_light_and_classic() {
        let mut a = Appearance::default();
        assert_eq!(a.look(), Look::Dark);
        a.brightness = UiBrightness::System;
        assert_eq!(a.look(), Look::Light);
        a.system_dark = true;
        assert_eq!(a.look(), Look::Dark);
        a.brightness = UiBrightness::Light;
        assert_eq!(a.look(), Look::Light);
        a.style = UiStyle::Classic;
        assert_eq!(a.look(), Look::Classic);
        a.style = UiStyle::Glass;
        assert_eq!(a.look(), Look::Glass);
        a.style = UiStyle::HighContrast;
        assert_eq!(a.look(), Look::HighContrast);
    }

    #[test]
    fn every_style_and_brightness_round_trips_through_the_slider() {
        let mut a = Appearance::default();
        for style in STYLES {
            a.style = style;
            let t = a.fraction(Field::UiStyle).unwrap();
            a.style = UiStyle::Auto;
            assert!(a.set_fraction(Field::UiStyle, t));
            assert_eq!(a.style, style);
        }
        for brightness in BRIGHTNESS {
            a.brightness = brightness;
            let t = a.fraction(Field::UiBrightness).unwrap();
            a.brightness = UiBrightness::System;
            assert!(a.set_fraction(Field::UiBrightness, t));
            assert_eq!(a.brightness, brightness);
        }
    }

    #[test]
    fn legacy_json_deserializes_cleanly_and_skips_runtime_fields() {
        let legacy: Appearance =
            serde_json::from_str(r#"{"style":"classic","brightness":"system"}"#).unwrap();
        assert_eq!(legacy.look(), Look::Classic);
        let empty: Appearance = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.look(), Look::Dark);

        let a = Appearance {
            pack_modern: true,
            style: UiStyle::Modern,
            ..Appearance::default()
        };
        let json = serde_json::to_string(&a).unwrap();
        let back: Appearance = serde_json::from_str(&json).unwrap();
        assert_eq!(back.style, UiStyle::Modern);
        assert!(!back.pack_modern);
    }
}
