//! 两套内置材质共用精度档位。旧设置里的浮雕版按写实版读取。

use super::{Field, Settings};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "serde_json::Value")]
pub enum BlockPack {
    /// 像素版，直接使用默认包。
    #[default]
    Classic,
    /// 写实版，在默认包上叠加写实贴图。
    Modern,
}

impl BlockPack {
    /// 从下到上叠在默认包上面的目录名。
    pub fn layers(self) -> &'static [&'static str] {
        match self {
            Self::Classic => &[],
            Self::Modern => &["modern"],
        }
    }

    /// 一格方块的贴图边长，单位为像素。
    pub fn sizes(self) -> &'static [u32] {
        &[16, 32, 64, 128, 256]
    }

    /// 没选过精度或旧值无效时的默认档。
    pub fn default_size(self) -> u32 {
        match self {
            Self::Classic => 16,
            Self::Modern => 256,
        }
    }

    pub(super) fn label_key(self) -> &'static str {
        match self {
            Self::Classic => "settings.val.pack_classic",
            Self::Modern => "settings.val.pack_modern",
        }
    }

    pub(super) fn fraction(self) -> f32 {
        match self {
            Self::Classic => 0.0,
            Self::Modern => 1.0,
        }
    }

    pub(super) fn at(fraction: f32) -> Self {
        if fraction < 0.5 {
            Self::Classic
        } else {
            Self::Modern
        }
    }
}

impl From<String> for BlockPack {
    fn from(name: String) -> Self {
        match name.as_str() {
            "modern" | "relief" => Self::Modern,
            _ => Self::Classic,
        }
    }
}

impl From<serde_json::Value> for BlockPack {
    fn from(value: serde_json::Value) -> Self {
        match value {
            serde_json::Value::String(name) => name.into(),
            _ => Self::default(),
        }
    }
}

/// 精度字段损坏时单独退回自动档，保留其余偏好。
pub(super) fn read_size<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(value.as_u64().and_then(|n| n.try_into().ok()).unwrap_or(0))
}

impl Settings {
    /// 归别的设置组管的字段，写进去并返回 `true`。
    pub(super) fn set_routed(&mut self, f: Field, t: f32) -> bool {
        self.set_pack_fraction(f, t)
            || self.upscale.set_fraction(f, t)
            || self.appearance.set_fraction(f, t)
    }

    /// 实际生效的材质精度。
    pub fn pack_size(&self) -> u32 {
        let pack = self.block_pack;
        match pack.sizes().contains(&self.texture_size) {
            true => self.texture_size,
            false => pack.default_size(),
        }
    }

    /// 材质包与精度两项的滑块位置；别的字段返回 `None`。
    pub(super) fn pack_fraction(&self, f: Field) -> Option<f32> {
        match f {
            Field::BlockPack => Some(self.block_pack.fraction()),
            Field::TextureSize => {
                let sizes = self.block_pack.sizes();
                let at = sizes.iter().position(|s| *s == self.pack_size())?;
                Some(at as f32 / sizes.len().saturating_sub(1).max(1) as f32)
            }
            _ => None,
        }
    }

    /// 按滑块位置写入，返回字段是否归这里管。
    pub(super) fn set_pack_fraction(&mut self, f: Field, t: f32) -> bool {
        match f {
            Field::BlockPack => self.block_pack = BlockPack::at(t),
            Field::TextureSize => {
                let sizes = self.block_pack.sizes();
                let at = (t * (sizes.len() - 1) as f32).round() as usize;
                self.texture_size = sizes[at.min(sizes.len() - 1)];
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n;

    #[test]
    fn both_packs_round_trip_every_size_and_keep_it_when_switching() {
        for (at, pack) in [(0.0, BlockPack::Classic), (1.0, BlockPack::Modern)] {
            let mut s = Settings::default();
            s.set_fraction(Field::BlockPack, at);
            for (i, size) in [16, 32, 64, 128, 256].into_iter().enumerate() {
                let t = i as f32 / 4.0;
                s.set_fraction(Field::TextureSize, t);
                let mut saved = Settings::from_json(&s.to_json()).unwrap();
                assert_eq!(saved.block_pack, pack);
                assert_eq!(saved.fraction(Field::BlockPack), at);
                assert_eq!(saved.texture_size, size);
                assert_eq!(saved.fraction(Field::TextureSize), t);
                assert_eq!(
                    saved.value_text(Field::TextureSize),
                    format!("{size}×{size}")
                );
                saved.set_fraction(Field::BlockPack, 1.0 - at);
                assert_ne!(saved.block_pack, pack);
                assert_eq!(saved.pack_size(), size);
                assert_eq!(
                    Settings::from_json(&saved.to_json()).unwrap().pack_size(),
                    size
                );
            }
        }
    }

    #[test]
    fn both_languages_show_the_two_choices() {
        for (locale, pixel, realistic) in [
            ("zh_cn", "像素版", "写实版"),
            ("en_us", "Pixel", "Realistic"),
        ] {
            i18n::with_override(i18n::build_localizer(locale, &[]), || {
                let mut s = Settings::default();
                for (t, expected) in [
                    (0.0, pixel),
                    (0.49, pixel),
                    (0.5, realistic),
                    (1.0, realistic),
                ] {
                    s.set_fraction(Field::BlockPack, t);
                    assert_eq!(s.value_text(Field::BlockPack), expected);
                }
            });
        }
    }

    #[test]
    fn old_relief_preferences_only_load_modern_over_the_default() {
        let s = Settings::from_json(r#"{"block_pack":"relief","texture_size":128}"#).unwrap();
        assert_eq!(s.block_pack, BlockPack::Modern);
        assert_eq!(s.block_pack.layers(), &["modern"]);
        assert_eq!(s.pack_size(), 128);
        assert_eq!(serde_json::to_value(&s).unwrap()["block_pack"], "modern");
    }

    #[test]
    fn missing_or_invalid_preferences_fall_back_independently() {
        for text in [r#"{"block_pack":"later"}"#, r#"{"block_pack":false}"#, "{}"] {
            let s = Settings::from_json(text).unwrap();
            assert_eq!(s.block_pack, BlockPack::Classic);
            assert!(s.block_pack.layers().is_empty());
            assert_eq!(s.pack_size(), 16);
        }
        let mut s = Settings::default();
        s.set_fraction(Field::BlockPack, 1.0);
        assert_eq!(s.pack_size(), 256);
        for value in ["0", "48", "512", "-1", "null", r#""large""#] {
            let json = format!(r#"{{"block_pack":"modern","texture_size":{value}}}"#);
            let mut saved = Settings::from_json(&json).unwrap();
            assert_eq!(saved.block_pack, BlockPack::Modern);
            assert_eq!(saved.pack_size(), 256);
            saved.set_fraction(Field::BlockPack, 0.0);
            assert_eq!(saved.pack_size(), 16);
        }
    }
}
