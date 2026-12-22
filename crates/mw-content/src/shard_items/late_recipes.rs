//! 几组后来添的手工规则配方，按固定先后接在耗材配方之后。

use serde_json::Value;

use super::{controller_recipes, drawer_recipes, refinery_recipes};

/// 抽屉柜、控制器、炼化催化剂。
pub(super) fn late_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = drawer_recipes::drawer_recipes(exists);
    out.extend(controller_recipes::controller_recipes(exists));
    out.extend(refinery_recipes::refinery_recipes(exists));
    out
}
