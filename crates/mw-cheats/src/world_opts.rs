//! 世界模式、难度、极限硬核、奖励箱与世界类型预设的持久化模型与校验。

mod codec;

pub use codec::{
    decode_fallen_players, decode_flat_layers, default_flat_layers, encode_fallen_players,
    encode_flat_layers, validate_flat_layers, FlatLayer, MAX_FLAT_HEIGHT, MAX_FLAT_LAYERS,
};

use crate::{Difficulty, GameMode};

/// 权威世界选项存档域键（与 `GAMERULES_DOMAIN` 并列落盘）。
pub const WORLD_OPTIONS_DOMAIN: &str = "authority-world-options";

/// 建档元信息里记录初始世界选项的键。
pub const WORLD_OPTIONS_META_KEY: &str = "world.options";

/// 极限硬核模式下已阵亡玩家集合的存档域键。
pub const HARDCORE_FALLEN_DOMAIN: &str = "authority-hardcore-fallen";

/// 预设名：大群系。
pub const LARGE_BIOMES_PRESET: &str = "large_biomes";

/// 预设名：放大化。
pub const AMPLIFIED_PRESET: &str = "amplified";

/// 预设前缀：单一群系（后接生态短名）。
pub const SINGLE_BIOME_PREFIX: &str = "single_biome:";

/// 预设名：超平坦。
pub const FLAT_PRESET_WORD: &str = "flat";

/// 预设前缀：自定义层厚超平坦（后接 `block*thickness,...`）。
pub const FLAT_PRESET_PREFIX: &str = "flat:";

/// 世界生成预设类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorldPresetKind {
    /// 默认地形。
    #[default]
    Standard,
    /// 超平坦（可自定义层厚）。
    Flat,
    /// 大群系。
    LargeBiomes,
    /// 放大化。
    Amplified,
    /// 单一群系。
    SingleBiome,
}

impl WorldPresetKind {
    /// 全部预设类型。
    pub const ALL: [Self; 5] = [
        Self::Standard,
        Self::Flat,
        Self::LargeBiomes,
        Self::Amplified,
        Self::SingleBiome,
    ];

    /// 规范名称。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Flat => FLAT_PRESET_WORD,
            Self::LargeBiomes => LARGE_BIOMES_PRESET,
            Self::Amplified => AMPLIFIED_PRESET,
            Self::SingleBiome => "single_biome",
        }
    }

    /// 从单词解析。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "standard" | "default" => Some(Self::Standard),
            "flat" | "superflat" => Some(Self::Flat),
            "large_biomes" => Some(Self::LargeBiomes),
            "amplified" => Some(Self::Amplified),
            "single_biome" => Some(Self::SingleBiome),
            _ => None,
        }
    }
}

/// 从地形包目录选择的预设。摘要确认建档时的定义与玩家所选一致。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandscapeSelection {
    /// 包内稳定标识，包括命名空间和预设路径。
    pub id: String,
    /// 已校验定义的摘要。
    pub digest: u64,
}

/// 持久化世界选项（单机与独立服务端共用）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldOptions {
    /// 当前世界难度；若 `hardcore` 为 `true` 则恒锁定为 [`Difficulty::Hard`]。
    pub difficulty: Difficulty,
    /// 是否开启极限硬核模式（单命 + 锁定困难难度）。
    pub hardcore: bool,
    /// 建档时指定的默认初始游戏模式。
    pub initial_mode: GameMode,
    /// 是否在出生点附近生成奖励箱。
    pub bonus_chest: bool,
    /// 奖励箱是否已完成首次生成（防止重启重复刷箱）。
    pub bonus_chest_placed: bool,
    /// 世界生成预设类型。
    pub preset: WorldPresetKind,
    /// 选择地形包时旧预设字段须为标准世界。
    pub landscape: Option<LandscapeSelection>,
    /// 自定义超平坦层配置。
    pub flat_layers: Vec<FlatLayer>,
    /// 单一群系预设的目标生态短名。
    pub single_biome: String,
}

impl Default for WorldOptions {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Normal,
            hardcore: false,
            initial_mode: GameMode::Survival,
            bonus_chest: false,
            bonus_chest_placed: false,
            preset: WorldPresetKind::Standard,
            landscape: None,
            flat_layers: default_flat_layers(),
            single_biome: "meadow".to_owned(),
        }
    }
}

impl WorldOptions {
    /// 生效难度：极限硬核模式恒返回困难。
    #[must_use]
    pub const fn effective_difficulty(&self) -> Difficulty {
        if self.hardcore {
            Difficulty::Hard
        } else {
            self.difficulty
        }
    }

    /// 尝试修改难度；极限硬核世界拒绝任何非困难修改。
    pub fn set_difficulty(&mut self, next: Difficulty) -> Result<(), &'static str> {
        if self.hardcore && next != Difficulty::Hard {
            return Err("hardcore world locks difficulty to hard");
        }
        self.difficulty = if self.hardcore {
            Difficulty::Hard
        } else {
            next
        };
        Ok(())
    }

    /// 生成供世界生成器与元数据钉选使用的预设字符串。
    #[must_use]
    pub fn preset_string(&self) -> String {
        if let Some(selected) = &self.landscape {
            return selected.id.clone();
        }
        match self.preset {
            WorldPresetKind::Standard => "standard".to_owned(),
            WorldPresetKind::Flat => {
                if self.flat_layers == default_flat_layers() {
                    FLAT_PRESET_WORD.to_owned()
                } else {
                    match encode_flat_layers(&self.flat_layers) {
                        Ok(spec) => format!("{FLAT_PRESET_PREFIX}{spec}"),
                        Err(_) => FLAT_PRESET_WORD.to_owned(),
                    }
                }
            }
            WorldPresetKind::LargeBiomes => LARGE_BIOMES_PRESET.to_owned(),
            WorldPresetKind::Amplified => AMPLIFIED_PRESET.to_owned(),
            WorldPresetKind::SingleBiome => format!("{SINGLE_BIOME_PREFIX}{}", self.single_biome),
        }
    }
}

pub(super) fn is_valid_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b':')
        })
}
