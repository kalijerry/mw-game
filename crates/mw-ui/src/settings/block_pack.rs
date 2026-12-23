//! 自带的三套材质包。存盘用名字，认不出的名字按经典版。

use super::{Field, Settings};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum BlockPack {
    /// 像素颗粒感，默认 32 像素，配经典浅灰界面。
    #[default]
    Classic,
    /// 32 像素平滑明亮，配现代扁平界面。
    Modern,
    /// 写实版再加鼓起版的砖、土、石：整块凸起、缝更深。
    Relief,
}

impl BlockPack {
    /// 从下到上叠在默认包上面的目录名；经典版就是默认包本身。
    pub fn layers(self) -> &'static [&'static str] {
        match self {
            Self::Classic => &[],
            Self::Modern => &["modern"],
            Self::Relief => &["modern", "relief"],
        }
    }

    /// 这套包能选的精度（一格方块的贴图边长，像素）。
    pub fn sizes(self) -> &'static [u32] {
        match self {
            Self::Classic => &[16, 32, 64],
            Self::Modern | Self::Relief => &[64, 128, 256],
        }
    }

    /// 没选过精度，或选的值不归这套包时用哪一档。
    pub fn default_size(self) -> u32 {
        match self {
            Self::Classic => 32,
            Self::Modern | Self::Relief => 256,
        }
    }

    pub(super) fn label_key(self) -> &'static str {
        match self {
            Self::Classic => "settings.val.pack_classic",
            Self::Modern => "settings.val.pack_modern",
            Self::Relief => "settings.val.pack_relief",
        }
    }

    pub(super) fn fraction(self) -> f32 {
        match self {
            Self::Classic => 0.0,
            Self::Modern => 0.5,
            Self::Relief => 1.0,
        }
    }

    pub(super) fn at(fraction: f32) -> Self {
        if fraction < 0.25 {
            Self::Classic
        } else if fraction < 0.75 {
            Self::Modern
        } else {
            Self::Relief
        }
    }
}

impl From<String> for BlockPack {
    fn from(name: String) -> Self {
        match name.as_str() {
            "modern" => Self::Modern,
            "relief" => Self::Relief,
            _ => Self::Classic,
        }
    }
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

    #[test]
    fn the_choice_survives_the_slider_and_the_file() {
        let mut s = Settings::default();
        assert_eq!(s.block_pack, BlockPack::Classic);
        for (at, pack) in [(0.5, BlockPack::Modern), (1.0, BlockPack::Relief)] {
            s.set_fraction(Field::BlockPack, at);
            let saved = Settings::from_json(&s.to_json()).unwrap();
            assert_eq!(saved.block_pack, pack);
            assert_eq!(saved.fraction(Field::BlockPack), at);
        }
    }

    #[test]
    fn each_pack_keeps_to_its_own_sizes() {
        let mut s = Settings {
            block_pack: BlockPack::Modern,
            ..Settings::default()
        };
        assert_eq!(s.pack_size(), 256);
        s.set_fraction(Field::TextureSize, 0.5);
        assert_eq!(s.pack_size(), 128);
        assert_eq!(Settings::from_json(&s.to_json()).unwrap().pack_size(), 128);
        // 128 不归像素版，回到它的默认档；三档都选得到。
        s.block_pack = BlockPack::Classic;
        assert_eq!(s.pack_size(), 32);
        for (at, size) in [(0.0, 16), (0.5, 32), (1.0, 64)] {
            s.set_fraction(Field::TextureSize, at);
            assert_eq!(s.pack_size(), size);
        }
    }

    #[test]
    fn unknown_and_missing_names_mean_classic() {
        for text in [r#"{"block_pack": "later"}"#, "{}"] {
            assert_eq!(
                Settings::from_json(text).unwrap().block_pack,
                BlockPack::Classic
            );
        }
    }
}
