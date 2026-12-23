//! 配方组方案导入导出编解码：版本校验、规模上限保护与未知键宽容迁移。

use crate::bookmark::{BookmarkEntry, RecipeGroup};
use crate::{ItemRegistry, RecipeRegistry};
use serde::{Deserialize, Serialize};
use std::fmt;

/// 配方组导入导出方案格式版本。
pub const PRESET_VERSION: u32 = 1;
/// 单份配方组方案允许的最大条目数。
pub const MAX_PRESET_ENTRIES: usize = 256;
/// 导入导出 JSON 字符串的最大字节数（64 KiB）。
pub const MAX_PRESET_BYTES: usize = 64 * 1024;

/// 配方组方案编解码与校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PresetError {
    /// 文本长度超出 64 KiB 上限。
    PayloadTooLarge {
        /// 实际字节数。
        len: usize,
        /// 允许的最大字节数。
        max: usize,
    },
    /// JSON 解析或序列化失败。
    InvalidJson(String),
    /// 方案版本号不受支持。
    UnsupportedVersion {
        /// 读到的版本号。
        found: u32,
        /// 当前支持的版本号。
        expected: u32,
    },
    /// 方案内条目数超出上限。
    TooManyEntries {
        /// 实际条目数。
        count: usize,
        /// 允许的最大条目数。
        max: usize,
    },
}

impl fmt::Display for PresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PayloadTooLarge { len, max } => write!(f, "preset too large: {len} > {max}"),
            Self::InvalidJson(msg) => write!(f, "invalid preset json: {msg}"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported preset version {found} (expected {expected})"
                )
            }
            Self::TooManyEntries { count, max } => write!(f, "too many entries: {count} > {max}"),
        }
    }
}

impl std::error::Error for PresetError {}

/// 可导入导出的版本化配方组方案。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeGroupPreset {
    /// 方案格式版本，当前固定为 [`PRESET_VERSION`]。
    pub version: u32,
    /// 导出的配方组内容。
    pub group: RecipeGroup,
}

/// 方案导入结果：即使存在未知物品或配方键也保留分组结构，供上层提示警告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetImportReport {
    /// 收敛边界后的导入分组。
    pub group: RecipeGroup,
    /// 当前内容包中找不到的物品稳定键（已去重）。
    pub unknown_items: Vec<String>,
    /// 当前内容包中找不到的配方标识（已去重）。
    pub unknown_recipes: Vec<String>,
}

fn push_unique(list: &mut Vec<String>, value: &str) {
    if !list.iter().any(|existing| existing == value) {
        list.push(value.to_owned());
    }
}

fn check_limits(len: usize, entries: usize) -> Result<(), PresetError> {
    if len > MAX_PRESET_BYTES {
        return Err(PresetError::PayloadTooLarge {
            len,
            max: MAX_PRESET_BYTES,
        });
    }
    if entries > MAX_PRESET_ENTRIES {
        return Err(PresetError::TooManyEntries {
            count: entries,
            max: MAX_PRESET_ENTRIES,
        });
    }
    Ok(())
}

impl RecipeGroupPreset {
    /// 从现有配方组构建可导出的版本化方案，校验条目数上限并收敛数量边界。
    pub fn from_group(group: &RecipeGroup) -> Result<Self, PresetError> {
        check_limits(0, group.entries.len())?;
        Ok(Self {
            version: PRESET_VERSION,
            group: group.clone().clamped(),
        })
    }

    /// 编码为确定性 JSON 字符串，并校验输出不超过 64 KiB。
    pub fn encode_json(&self) -> Result<String, PresetError> {
        check_limits(0, self.group.entries.len())?;
        let clean = Self {
            version: PRESET_VERSION,
            group: self.group.clone().clamped(),
        };
        let text = serde_json::to_string_pretty(&clean)
            .map_err(|e| PresetError::InvalidJson(e.to_string()))?;
        check_limits(text.len(), 0)?;
        Ok(text)
    }

    /// 仅校验格式、版本、字节上限与条目上限并解码。
    pub fn decode_json(text: &str) -> Result<Self, PresetError> {
        check_limits(text.len(), 0)?;
        let mut preset: Self =
            serde_json::from_str(text).map_err(|e| PresetError::InvalidJson(e.to_string()))?;
        if preset.version != PRESET_VERSION {
            return Err(PresetError::UnsupportedVersion {
                found: preset.version,
                expected: PRESET_VERSION,
            });
        }
        check_limits(0, preset.group.entries.len())?;
        preset.group = preset.group.clamped();
        Ok(preset)
    }

    /// 解码方案并对照当前物品与配方注册表核查未知键；未知键不报错，收集到报告中。
    pub fn import_json(
        text: &str,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> Result<PresetImportReport, PresetError> {
        let preset = Self::decode_json(text)?;
        let (mut unknown_items, mut unknown_recipes) = (Vec::new(), Vec::new());
        for entry in &preset.group.entries {
            match entry {
                BookmarkEntry::PinnedItem { item_key, .. } if items.id(item_key).is_none() => {
                    push_unique(&mut unknown_items, item_key);
                }
                BookmarkEntry::SavedRecipe {
                    recipe_id,
                    output_key,
                    pinned_inputs,
                    ..
                } => {
                    if recipes.get(recipe_id).is_none() {
                        push_unique(&mut unknown_recipes, recipe_id);
                    }
                    for key in std::iter::once(output_key).chain(pinned_inputs.values()) {
                        if items.id(key).is_none() {
                            push_unique(&mut unknown_items, key);
                        }
                    }
                }
                BookmarkEntry::PinnedItem { .. } => {}
            }
        }
        Ok(PresetImportReport {
            group: preset.group,
            unknown_items,
            unknown_recipes,
        })
    }
}
