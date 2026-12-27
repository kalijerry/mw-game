//! 按族分开的工作台摆法表。新的一张表在这里登记，不再往上层加行。

use serde_json::Value;

pub(super) mod acid_recipes;
mod bio_recipes;
mod breeding;
pub(super) mod coke_recipes;
mod control_recipes;
mod converter_recipes;
mod defense_recipes;
mod farm_module_recipes;
mod field_gear;
mod fixture_recipes;
mod flower_recipes;
mod life_recipes;
mod logistics_part_recipes;
mod magic_tool_recipes;
mod orchard_recipes;
mod pipe_recipes;
mod realm;
mod relic_recipes;
mod rotor_recipes;
mod storage_recipes;
mod suit_recipes;
mod survey_recipes;

/// 魔法器具的料和产物要到魔法分片接入后才齐，单独给 mw-packs 追加。
pub fn late_magic_recipes(exists: impl Fn(&str) -> bool) -> String {
    let mut rows = magic_tool_recipes::magic_tool_recipes(&exists);
    rows.extend(life_recipes::recipes(&exists));
    serde_json::json!({ "recipes": rows }).to_string()
}

/// 按固定顺序拼出全部表的配方。
pub(super) fn workbench_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    [
        storage_recipes::storage_recipes(exists),
        pipe_recipes::pipe_recipes(exists),
        control_recipes::control_recipes(exists),
        rotor_recipes::rotor_recipes(exists),
        relic_recipes::relic_recipes(exists),
        field_gear::recipes(exists),
        converter_recipes::converter_recipes(exists),
        fixture_recipes::fixture_recipes(exists),
        defense_recipes::defense_recipes(exists),
        suit_recipes::suit_recipes(exists),
        survey_recipes::survey_recipes(exists),
        logistics_part_recipes::logistics_part_recipes(exists),
        bio_recipes::bio_recipes(exists),
        breeding::recipes(exists),
        orchard_recipes::orchard_recipes(exists),
        flower_recipes::flower_recipes(exists),
        acid_recipes::acid_recipes(exists),
        coke_recipes::coke_recipes(exists),
        farm_module_recipes::farm_module_recipes(exists),
        realm::recipes(exists),
    ]
    .concat()
}
