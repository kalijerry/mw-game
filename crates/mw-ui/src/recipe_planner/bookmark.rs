//! 可命名的算料书签方案：支持序列化/反序列化、节点折叠、步骤勾选与 HUD 钉住状态。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::catalog::PlannerRes;

/// 算料书签方案格式版本。
pub const PLAN_BOOKMARK_VERSION: u32 = 1;
/// 单份书签集允许保存的最大方案数量。
pub const MAX_PLAN_BOOKMARKS: usize = 64;
/// 序列化 JSON 允许的最大字节数（64 KiB）。
pub const MAX_PLAN_BOOKMARK_BYTES: usize = 64 * 1024;

/// 算料书签编解码错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanBookmarkError {
    /// 文本长度超出上限。
    PayloadTooLarge {
        /// 实际字节数。
        len: usize,
        /// 允许上限。
        max: usize,
    },
    /// 方案数量超出上限。
    TooManyBookmarks {
        /// 实际数量。
        count: usize,
        /// 允许上限。
        max: usize,
    },
    /// JSON 解析或编码失败。
    InvalidJson(String),
    /// 格式版本不受支持。
    UnsupportedVersion {
        /// 读到的版本。
        found: u32,
        /// 当前支持的版本。
        expected: u32,
    },
}

impl fmt::Display for PlanBookmarkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PayloadTooLarge { len, max } => {
                write!(f, "plan bookmark payload too large: {len} > {max}")
            }
            Self::TooManyBookmarks { count, max } => {
                write!(f, "too many plan bookmarks: {count} > {max}")
            }
            Self::InvalidJson(msg) => write!(f, "invalid plan bookmark json: {msg}"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported plan bookmark version {found} (expected {expected})"
                )
            }
        }
    }
}

impl std::error::Error for PlanBookmarkError {}

/// 单条可命名的产线算料书签方案。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanBookmark {
    /// 玩家可读的方案名称。
    pub name: String,
    /// 目标资源。
    pub target: PlannerRes,
    /// 目标数量（至少为 1）。
    pub count: u64,
    /// 替代配方覆盖表：资源 `pool_key` -> 选中的 `recipe_id`。
    #[serde(default)]
    pub recipe_overrides: BTreeMap<String, String>,
    /// 是否复用库存中已有中间产物。
    #[serde(default = "default_true")]
    pub reuse_held_stock: bool,
    /// 是否钉住到屏幕侧栏 HUD 跟踪缺口。
    #[serde(default)]
    pub pinned_hud: bool,
    /// 已折叠的树节点路径集合。
    #[serde(default)]
    pub collapsed_nodes: BTreeSet<String>,
    /// 已勾选完成的树节点路径集合。
    #[serde(default)]
    pub checked_steps: BTreeSet<String>,
}

fn default_true() -> bool {
    true
}

impl PlanBookmark {
    /// 新建一条默认展开、未钉住的算料方案。
    pub fn new(name: impl Into<String>, target: PlannerRes, count: u64) -> Self {
        Self {
            name: name.into(),
            target,
            count: count.max(1),
            recipe_overrides: BTreeMap::new(),
            reuse_held_stock: true,
            pinned_hud: false,
            collapsed_nodes: BTreeSet::new(),
            checked_steps: BTreeSet::new(),
        }
    }

    /// 切换指定节点的折叠状态，返回切换后是否处于折叠状态。
    pub fn toggle_collapsed(&mut self, path: &str) -> bool {
        if self.collapsed_nodes.remove(path) {
            false
        } else {
            self.collapsed_nodes.insert(path.to_owned());
            true
        }
    }

    /// 切换指定步骤的勾选完成状态，返回切换后是否已勾选。
    pub fn toggle_checked(&mut self, path: &str) -> bool {
        if self.checked_steps.remove(path) {
            false
        } else {
            self.checked_steps.insert(path.to_owned());
            true
        }
    }

    /// 设置某资源的替代配方选择。
    pub fn set_recipe_override(
        &mut self,
        pool_key: impl Into<String>,
        recipe_id: impl Into<String>,
    ) {
        self.recipe_overrides
            .insert(pool_key.into(), recipe_id.into());
    }

    /// 规范化数量边界。
    pub fn normalized(mut self) -> Self {
        self.count = self.count.max(1);
        self
    }
}

/// 版本化的算料书签集合，用于存档持久化与恢复。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanBookmarkStore {
    /// 书签格式版本，当前固定为 [`PLAN_BOOKMARK_VERSION`]。
    pub version: u32,
    /// 已保存的方案列表。
    pub bookmarks: Vec<PlanBookmark>,
}

impl Default for PlanBookmarkStore {
    fn default() -> Self {
        Self {
            version: PLAN_BOOKMARK_VERSION,
            bookmarks: Vec::new(),
        }
    }
}

impl PlanBookmarkStore {
    /// 添加或按名称覆盖一条书签方案。
    pub fn upsert(&mut self, bookmark: PlanBookmark) -> Result<(), PlanBookmarkError> {
        let clean = bookmark.normalized();
        if let Some(existing) = self.bookmarks.iter_mut().find(|b| b.name == clean.name) {
            *existing = clean;
            return Ok(());
        }
        if self.bookmarks.len() >= MAX_PLAN_BOOKMARKS {
            return Err(PlanBookmarkError::TooManyBookmarks {
                count: self.bookmarks.len() + 1,
                max: MAX_PLAN_BOOKMARKS,
            });
        }
        self.bookmarks.push(clean);
        Ok(())
    }

    /// 按名称移除一条书签方案。
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.bookmarks.len();
        self.bookmarks.retain(|b| b.name != name);
        self.bookmarks.len() != before
    }

    /// 返回当前钉住到 HUD 侧栏的全部方案。
    pub fn pinned(&self) -> Vec<&PlanBookmark> {
        self.bookmarks.iter().filter(|b| b.pinned_hud).collect()
    }

    /// 编码为确定性 JSON 字符串，并校验体积与条目数上限。
    pub fn encode_json(&self) -> Result<String, PlanBookmarkError> {
        if self.bookmarks.len() > MAX_PLAN_BOOKMARKS {
            return Err(PlanBookmarkError::TooManyBookmarks {
                count: self.bookmarks.len(),
                max: MAX_PLAN_BOOKMARKS,
            });
        }
        let clean = Self {
            version: PLAN_BOOKMARK_VERSION,
            bookmarks: self
                .bookmarks
                .iter()
                .cloned()
                .map(PlanBookmark::normalized)
                .collect(),
        };
        let text = serde_json::to_string_pretty(&clean)
            .map_err(|e| PlanBookmarkError::InvalidJson(e.to_string()))?;
        if text.len() > MAX_PLAN_BOOKMARK_BYTES {
            return Err(PlanBookmarkError::PayloadTooLarge {
                len: text.len(),
                max: MAX_PLAN_BOOKMARK_BYTES,
            });
        }
        Ok(text)
    }

    /// 解码并校验版本号、字节上限与方案数量上限。
    pub fn decode_json(text: &str) -> Result<Self, PlanBookmarkError> {
        if text.len() > MAX_PLAN_BOOKMARK_BYTES {
            return Err(PlanBookmarkError::PayloadTooLarge {
                len: text.len(),
                max: MAX_PLAN_BOOKMARK_BYTES,
            });
        }
        let mut store: Self = serde_json::from_str(text)
            .map_err(|e| PlanBookmarkError::InvalidJson(e.to_string()))?;
        if store.version != PLAN_BOOKMARK_VERSION {
            return Err(PlanBookmarkError::UnsupportedVersion {
                found: store.version,
                expected: PLAN_BOOKMARK_VERSION,
            });
        }
        if store.bookmarks.len() > MAX_PLAN_BOOKMARKS {
            return Err(PlanBookmarkError::TooManyBookmarks {
                count: store.bookmarks.len(),
                max: MAX_PLAN_BOOKMARKS,
            });
        }
        store.bookmarks = store
            .bookmarks
            .into_iter()
            .map(PlanBookmark::normalized)
            .collect();
        Ok(store)
    }
}
