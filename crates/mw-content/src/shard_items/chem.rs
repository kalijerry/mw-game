//! 化工线的物品和配方：塑料树脂在 `polymer`，牌号与层压在 `grades`，残油废液在 `residue`，
//! 氟化工在 `fluorine`，磷化工在 `phosphorus`。

use serde_json::Value;

mod fluorine;
mod grades;
mod phosphorus;
mod polymer;
mod residue;

/// 化工线要追加到物品表的全部行。
pub(super) fn item_rows() -> Vec<Value> {
    [
        polymer::polymer_item_rows(),
        grades::grade_item_rows(),
        residue::residue_item_rows(),
        fluorine::fluorine_item_rows(),
        phosphorus::phosphorus_item_rows(),
    ]
    .concat()
}

/// 化工线的全部物品配方。
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    [
        polymer::polymer_recipes(exists),
        grades::grade_recipes(exists),
        residue::residue_recipes(exists),
        fluorine::fluorine_recipes(exists),
        phosphorus::phosphorus_recipes(exists),
    ]
    .concat()
}
