//! 收藏栏与配方组纯数据模型：稳定字符串键、确定性序列化与纯函数增删改查。
//!
//! 仅依赖标准库与 `serde` / `serde_json`，不碰图形、输入或文件系统。

mod ops;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// 收藏数据文件当前格式版本。
pub const BOOKMARK_STORE_VERSION: u32 = 1;
/// 配方组批量倍数下限。
pub const MIN_BATCH_MULTIPLIER: u32 = 1;
/// 配方组批量倍数上限。
pub const MAX_BATCH_MULTIPLIER: u32 = 9999;
/// 搜索历史最大保留条数。
pub const MAX_SEARCH_HISTORY: usize = 32;
/// 迁移或默认创建的初始分组标识。
pub const DEFAULT_GROUP_ID: &str = "default";

/// 按目标物品稳定键映射到首选配方标识，使用 `BTreeMap` 保证序列化键序确定。
pub type PreferredRecipe = BTreeMap<String, String>;

fn default_one() -> u32 {
    MIN_BATCH_MULTIPLIER
}

fn default_version() -> u32 {
    BOOKMARK_STORE_VERSION
}

mod slot_map {
    use serde::{de, Deserialize, Deserializer, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S: Serializer>(
        map: &BTreeMap<u16, String>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_map(map.iter().map(|(k, v)| (k.to_string(), v)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<u16, String>, D::Error> {
        let raw = BTreeMap::<String, String>::deserialize(deserializer)?;
        raw.into_iter()
            .map(|(k, v)| k.parse::<u16>().map(|n| (n, v)).map_err(de::Error::custom))
            .collect()
    }
}

/// 配方组运作模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupMode {
    /// 独立清单模式：仅作为扁平收藏条目展示。
    #[default]
    ListMode,
    /// 工艺链模式：参与多配方材料清单联动求解。
    ChainMode,
}

/// 配方组内的单条收藏记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BookmarkEntry {
    /// 收藏的单个物品及目标数量。
    PinnedItem {
        /// 物品稳定字符串键。
        item_key: String,
        /// 目标数量（至少为 1）。
        #[serde(default = "default_one")]
        target_count: u32,
    },
    /// 收藏的具体配方及可选的槽位替代原料锁定。
    SavedRecipe {
        /// 配方稳定标识。
        recipe_id: String,
        /// 成品物品稳定字符串键。
        output_key: String,
        /// 目标产出份数（至少为 1）。
        #[serde(default = "default_one")]
        target_count: u32,
        /// 按输入槽位序号锁定的替代原料物品键。
        #[serde(default, with = "slot_map")]
        pinned_inputs: BTreeMap<u16, String>,
    },
}

impl BookmarkEntry {
    /// 返回关联的主物品稳定键（物品条目为自身，配方条目为成品键）。
    pub fn item_key(&self) -> &str {
        match self {
            Self::PinnedItem { item_key, .. } => item_key,
            Self::SavedRecipe { output_key, .. } => output_key,
        }
    }

    /// 收敛条目中的数量下限，避免 0 份或非法值。
    pub fn clamped(self) -> Self {
        match self {
            Self::PinnedItem {
                item_key,
                target_count,
            } => Self::PinnedItem {
                item_key,
                target_count: target_count.max(MIN_BATCH_MULTIPLIER),
            },
            Self::SavedRecipe {
                recipe_id,
                output_key,
                target_count,
                pinned_inputs,
            } => Self::SavedRecipe {
                recipe_id,
                output_key,
                target_count: target_count.max(MIN_BATCH_MULTIPLIER),
                pinned_inputs,
            },
        }
    }
}

/// 一组收藏物品或工艺链配方。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecipeGroup {
    /// 分组唯一标识。
    pub id: String,
    /// 分组名称。
    pub name: String,
    /// 独立清单或工艺链模式。
    pub mode: GroupMode,
    /// 左侧收藏栏中是否折叠。
    pub collapsed: bool,
    /// 整组批量缩放倍数，合法范围 `1..=9999`。
    #[serde(default = "default_one")]
    pub batch_multiplier: u32,
    /// 组内条目，按展示顺序排列。
    pub entries: Vec<BookmarkEntry>,
    /// 是否钉选到 HUD 备忘。
    pub pinned_hud: bool,
}

impl Default for RecipeGroup {
    fn default() -> Self {
        Self::new(DEFAULT_GROUP_ID, DEFAULT_GROUP_ID, GroupMode::ListMode)
    }
}

impl RecipeGroup {
    /// 新建一个空配方组，默认倍数为 1。
    pub fn new(id: impl Into<String>, name: impl Into<String>, mode: GroupMode) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            mode,
            collapsed: false,
            batch_multiplier: MIN_BATCH_MULTIPLIER,
            entries: Vec::new(),
            pinned_hud: false,
        }
    }

    /// 将倍数与各条目数量收敛到合法范围。
    pub fn clamped(mut self) -> Self {
        self.batch_multiplier = self
            .batch_multiplier
            .clamp(MIN_BATCH_MULTIPLIER, MAX_BATCH_MULTIPLIER);
        self.entries = self
            .entries
            .into_iter()
            .map(BookmarkEntry::clamped)
            .collect();
        self
    }
}

/// 收藏仓库反序列化或版本校验失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookmarkError {
    /// JSON 文本格式非法。
    InvalidJson(String),
    /// 文件格式版本号不受支持。
    UnsupportedVersion {
        /// 读到的版本号。
        found: u32,
        /// 当前支持的版本号。
        expected: u32,
    },
}

impl fmt::Display for BookmarkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson(msg) => write!(f, "invalid bookmark json: {msg}"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported bookmark version {found} (expected {expected})"
                )
            }
        }
    }
}

impl std::error::Error for BookmarkError {}

/// 收藏栏与配方组的持久化根对象。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookmarkStore {
    /// 持久化格式版本，当前固定为 [`BOOKMARK_STORE_VERSION`]。
    #[serde(default = "default_version")]
    pub version: u32,
    /// 玩家创建的全部配方组。
    pub groups: Vec<RecipeGroup>,
    /// 物品首选配方覆盖表（目标物品键 -> 配方标识）。
    pub preferred: PreferredRecipe,
    /// 最近的图鉴搜索历史，最多保留 [`MAX_SEARCH_HISTORY`] 条。
    pub search_history: Vec<String>,
}

impl Default for BookmarkStore {
    fn default() -> Self {
        Self::new()
    }
}
