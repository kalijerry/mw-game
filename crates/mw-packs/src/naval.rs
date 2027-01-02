//! 铁甲蒸汽海战可选玩法包的编排层转发与目录覆盖入口。

pub use mw_mod_naval::{data, NavalModule, NavalSnapshot, MANIFEST, NAVAL_ID};

use mw_items::{Catalog, DataError};

/// 在内置物品与配方全部装配完成后追加打捞物料并替换高阶舰炮与钢板配方门槛。
pub fn apply_catalog(catalog: &mut Catalog) -> Result<(), DataError> {
    catalog.append(data::NAVAL_ITEMS_JSON, r#"{"recipes":[]}"#)?;
    catalog.apply_overrides(data::NAVAL_RECIPE_GATES_JSON)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_catalog_adds_salvage_items_and_gates_recipes() {
        let mut catalog = Catalog::default();
        catalog
            .append(
                r#"{"items":[
                    {"key":"iron_ingot","name":"铁锭","category":"material","max_stack":64,"color":1},
                    {"key":"coal","name":"煤","category":"material","max_stack":64,"color":2},
                    {"key":"charcoal","name":"木炭","category":"material","max_stack":64,"color":3},
                    {"key":"stick","name":"木棍","category":"material","max_stack":64,"color":4},
                    {"key":"steel_hull_riveted","name":"铆接钢船板","category":"block","max_stack":64,"color":5},
                    {"key":"steel_hull_welded","name":"焊接钢船板","category":"block","max_stack":64,"color":6},
                    {"key":"gun_ring_light","name":"轻炮座圈","category":"device","max_stack":16,"color":7},
                    {"key":"gun_ring_heavy","name":"重炮座圈","category":"device","max_stack":16,"color":8},
                    {"key":"shell_heavy_ap","name":"重穿甲弹","category":"device","max_stack":16,"color":9},
                    {"key":"shell_heavy_he","name":"重高爆弹","category":"device","max_stack":16,"color":10}
                ]}"#,
                r#"{"recipes":[
                    {"id":"steel_hull_riveted","station":"workbench","shape":["II"],"key":{"I":"iron_ingot"},"output":{"item":"steel_hull_riveted","count":2}},
                    {"id":"steel_hull_welded","station":"workbench","shape":["IC"],"key":{"I":"iron_ingot","C":"coal"},"output":{"item":"steel_hull_welded","count":2}},
                    {"id":"gun_ring_heavy","station":"workbench","shape":["IR"],"key":{"I":"iron_ingot","R":"gun_ring_light"},"output":{"item":"gun_ring_heavy","count":1}},
                    {"id":"shell_heavy_ap","station":"workbench","shape":["IC"],"key":{"I":"iron_ingot","C":"charcoal"},"output":{"item":"shell_heavy_ap","count":2}},
                    {"id":"shell_heavy_he","station":"workbench","shape":["CI"],"key":{"I":"iron_ingot","C":"charcoal"},"output":{"item":"shell_heavy_he","count":2}}
                ]}"#,
            )
            .unwrap();
        apply_catalog(&mut catalog).unwrap();
        let (items, recipes) = catalog.build().unwrap();
        let steel = items.id("salvage_steel").expect("salvage_steel");
        let breech = items.id("salvage_breech").expect("salvage_breech");
        for id in [
            "steel_hull_riveted",
            "steel_hull_welded",
            "gun_ring_heavy",
            "shell_heavy_ap",
            "shell_heavy_he",
        ] {
            let r = recipes.all().iter().find(|r| r.id == id).unwrap();
            assert!(
                r.ingredients().iter().any(|s| s.item == steel),
                "{id} should require salvage_steel"
            );
            if id == "gun_ring_heavy" {
                assert!(r.ingredients().iter().any(|s| s.item == breech));
            }
        }
    }
}
