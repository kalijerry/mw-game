//! 产线算料规划器：递归配方树展开、原料/流体/工时/峰值功率总账、库存缺口与命名书签。
//!
//! 本模块为确定性纯逻辑层，全部集合使用 `BTreeMap` / `BTreeSet`，
//! 不读取墙钟、不启动线程、不修改背包或容器状态。

pub mod board;
pub mod bookmark;
pub mod catalog;
pub mod filter;
pub mod ledger;
pub mod tree;
pub mod validate;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bookmark;

pub use board::{
    build_target_board, BoardEntry, BoardError, TargetBoard, MAX_TARGET_BOARD_BYTES,
    TARGET_BOARD_VERSION,
};
pub use bookmark::{
    PlanBookmark, PlanBookmarkError, PlanBookmarkStore, MAX_PLAN_BOOKMARKS,
    MAX_PLAN_BOOKMARK_BYTES, PLAN_BOOKMARK_VERSION,
};
pub use catalog::{PlannerCatalog, PlannerRecipe, PlannerRes};
pub use filter::{filter_recipes, recipes_using_item, RecipeFilter};
pub use ledger::{summarize_ledger, LedgerLine, ResourceLedger, StationLoad};
pub use tree::{build_plan_tree, PlanEdge, PlanNode, PlanOptions, PlanTree, DEFAULT_MAX_DEPTH};
pub use validate::{
    prune_stale_bookmark_paths, validate_bookmark_store, StoreIssue, MAX_BOARD_NAME_BYTES,
};
