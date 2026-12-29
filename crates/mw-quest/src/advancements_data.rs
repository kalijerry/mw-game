//! 纯底座内置的六大分支进度里程碑树定义（零可选玩法包可用）。

use crate::advancements::AdvTree;

const BASE_JSON: &str = include_str!("advancements_base.json");

/// 加载纯底座内置的进度里程碑树（生存、炽隙、终境、冒险探索、农牧、信号生电）。
pub fn default_advancements() -> AdvTree {
    AdvTree::from_json(BASE_JSON).expect("内置进度里程碑树 JSON 合法")
}
