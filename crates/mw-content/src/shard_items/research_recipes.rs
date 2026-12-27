//! 研究解锁的做法：同一种产物的更省、更快或换路线的配方。
//!
//! 数据在 `data/research_recipes.json`，编号与 `mw-research` 研究表里的 `recipe.<编号>` 解锁项对应。
//! 编号一律以 `shardm_lab_` 开头，配方查询界面按这个前缀标“需研究”。
//! 这些配方只在研究完成后能用，锁在机器宿主那一侧；原配方不受影响。

use mw_items::{Catalog, DataError};
use serde_json::{json, Value};

const DATA: &str = include_str!("../../data/research_recipes.json");

fn rows() -> Vec<Value> {
    serde_json::from_str(DATA).expect("研究配方表须为合法 JSON")
}

/// 全部研究配方的编号。
pub fn research_recipe_ids() -> Vec<String> {
    rows()
        .iter()
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect()
}

/// 接在分片物品与配方之后追加：排在同工位原配方后面，自动选料时不抢原配方的料。
/// 产物或配料没装进来的那条跳过。
pub(super) fn append(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let known = |v: &Value| v["item"].as_str().is_some_and(exists);
    let recipes: Vec<Value> = rows()
        .into_iter()
        .filter(|r| {
            known(&r["output"]) && r["inputs"].as_array().is_some_and(|i| i.iter().all(known))
        })
        .collect();
    catalog.append(
        &json!({ "items": [] }).to_string(),
        &json!({ "recipes": recipes }).to_string(),
    )
}
