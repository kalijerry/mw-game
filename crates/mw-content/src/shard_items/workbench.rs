//! 按族分开的工作台摆法表。新的一张表在这里登记，不再往上层加行。

use serde_json::Value;

mod control_recipes;
mod defense_recipes;
mod fixture_recipes;
mod pipe_recipes;
mod rotor_recipes;
mod storage_recipes;
mod suit_recipes;
mod survey_recipes;

/// 按固定顺序拼出全部表的配方。
pub(super) fn workbench_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    [
        storage_recipes::storage_recipes(exists),
        pipe_recipes::pipe_recipes(exists),
        control_recipes::control_recipes(exists),
        rotor_recipes::rotor_recipes(exists),
        fixture_recipes::fixture_recipes(exists),
        defense_recipes::defense_recipes(exists),
        suit_recipes::suit_recipes(exists),
        survey_recipes::survey_recipes(exists),
    ]
    .concat()
}
