//! 算料书签集静态/目录一致性校验与过期路径清理。

use std::collections::BTreeSet;

use super::bookmark::{PlanBookmark, PlanBookmarkStore};
use super::catalog::PlannerCatalog;
use super::tree::PlanTree;

/// 单条算料书签名称允许的最大字节数。
pub const MAX_BOARD_NAME_BYTES: usize = 128;

/// 书签集静态与目录一致性校验问题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreIssue {
    /// 书签名称为空或仅含空白字符。
    EmptyName {
        /// 书签在列表中的下标。
        index: usize,
    },
    /// 书签名称字节长度超出 [`MAX_BOARD_NAME_BYTES`]。
    NameTooLong {
        /// 书签在列表中的下标。
        index: usize,
        /// 实际字节长度。
        len: usize,
        /// 允许上限。
        max: usize,
    },
    /// 存在重复的书签名称。
    DuplicateName {
        /// 重复的书签名称。
        name: String,
    },
    /// 书签目标数量为 0。
    ZeroCount {
        /// 书签名称。
        name: String,
    },
    /// 目标资源在当前目录中找不到任何产出配方。
    UnknownTargetRecipe {
        /// 书签名称。
        name: String,
        /// 目标资源的 `pool_key`。
        target_key: String,
    },
    /// 替代配方覆盖项指向了不存在或不产出对应资源的配方。
    UnknownOverride {
        /// 书签名称。
        name: String,
        /// 资源 `pool_key`。
        pool_key: String,
        /// 失效的 `recipe_id`。
        recipe_id: String,
    },
}

/// 校验书签集的名称、数量与配方目录引用完整性。
pub fn validate_bookmark_store(
    store: &PlanBookmarkStore,
    catalog: &PlannerCatalog,
) -> Vec<StoreIssue> {
    let mut issues = Vec::new();
    let mut seen_names = BTreeSet::new();

    for (index, bm) in store.bookmarks.iter().enumerate() {
        let trimmed = bm.name.trim();
        if trimmed.is_empty() {
            issues.push(StoreIssue::EmptyName { index });
        } else if bm.name.len() > MAX_BOARD_NAME_BYTES {
            issues.push(StoreIssue::NameTooLong {
                index,
                len: bm.name.len(),
                max: MAX_BOARD_NAME_BYTES,
            });
        }
        if !seen_names.insert(bm.name.clone()) {
            issues.push(StoreIssue::DuplicateName {
                name: bm.name.clone(),
            });
        }
        if bm.count == 0 {
            issues.push(StoreIssue::ZeroCount {
                name: bm.name.clone(),
            });
        }
        let target_key = bm.target.pool_key();
        if catalog.makers_for(&target_key).is_empty() {
            issues.push(StoreIssue::UnknownTargetRecipe {
                name: bm.name.clone(),
                target_key,
            });
        }
        for (pool_key, recipe_id) in &bm.recipe_overrides {
            let valid = catalog
                .makers_for(pool_key)
                .iter()
                .any(|r| &r.id == recipe_id);
            if !valid {
                issues.push(StoreIssue::UnknownOverride {
                    name: bm.name.clone(),
                    pool_key: pool_key.clone(),
                    recipe_id: recipe_id.clone(),
                });
            }
        }
    }
    issues
}

/// 清理书签中已不在当前 [`PlanTree`] 内出现的折叠与勾选路径，返回被移除的条数。
pub fn prune_stale_bookmark_paths(bookmark: &mut PlanBookmark, tree: &PlanTree) -> usize {
    let live: BTreeSet<&str> = tree.nodes.iter().map(|n| n.path.as_str()).collect();
    let collapsed_before = bookmark.collapsed_nodes.len();
    let checked_before = bookmark.checked_steps.len();
    bookmark
        .collapsed_nodes
        .retain(|p| live.contains(p.as_str()));
    bookmark.checked_steps.retain(|p| live.contains(p.as_str()));
    (collapsed_before - bookmark.collapsed_nodes.len())
        + (checked_before - bookmark.checked_steps.len())
}
