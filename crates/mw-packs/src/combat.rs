//! 战斗包的内容声明：全部来自 `mw-mod-combat::host`，单机与服务端同一份。战斗包不带方块。

use crate::registry::{ActorKind, PackContent};
use mw_items::{Catalog, DataError};
use mw_mod_combat::host;

/// 战斗包。
pub(crate) struct Combat;

/// 战斗包独有物品声明（四阶剑已由基础沙盒先登记时使用，避免重复键报错）。
const COMBAT_UNIQUE_ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "bone", "name": "骨头", "category": "material", "max_stack": 64, "color": 15263960}
  ]
}"#;

impl PackContent for Combat {
    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        let swords_present = [
            host::WOODEN_SWORD,
            host::STONE_SWORD,
            host::COPPER_SWORD,
            host::IRON_SWORD,
        ]
        .iter()
        .all(|k| catalog.has_item(k));
        if swords_present {
            catalog.append(COMBAT_UNIQUE_ITEMS_JSON, r#"{"recipes":[]}"#)
        } else {
            catalog.append(host::COMBAT_ITEMS_JSON, host::COMBAT_RECIPES_JSON)
        }
    }

    fn actor_kinds(&self) -> Vec<ActorKind> {
        host::ACTOR_KINDS
            .iter()
            .map(|&kind| ActorKind {
                kind,
                spec: if kind == mw_mod_combat::later::HOUND_KIND {
                    host::HOUND_SPEC
                } else if kind == host::ARROW_KIND {
                    host::ARROW_SPEC
                } else {
                    host::MOB_SPEC
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_pack_declares_all_melee_weapons_and_actors() {
        let mut catalog = Catalog::default();
        // 战斗包武器配方引用的基础材料由沙盒提供，这里显式喂入最小材料集校验配方可解析。
        catalog
            .append(
                r#"{"items":[
                    {"key":"plank","name":"木板","category":"material","max_stack":64,"color":1},
                    {"key":"stick","name":"木棍","category":"material","max_stack":64,"color":2},
                    {"key":"cobble","name":"圆石","category":"material","max_stack":64,"color":3},
                    {"key":"copper_ingot","name":"铜锭","category":"material","max_stack":64,"color":4},
                    {"key":"iron_ingot","name":"铁锭","category":"material","max_stack":64,"color":5}
                ]}"#,
                r#"{"recipes":[]}"#,
            )
            .unwrap();
        Combat.append_items(&mut catalog).unwrap();
        let (items, recipes) = catalog.build().unwrap();
        for key in [
            host::WOODEN_SWORD,
            host::STONE_SWORD,
            host::COPPER_SWORD,
            host::IRON_SWORD,
            host::BONE_ITEM,
        ] {
            assert!(items.id(key).is_some(), "缺少战斗物品 {key}");
        }
        for id in [
            host::WOODEN_SWORD,
            host::STONE_SWORD,
            host::COPPER_SWORD,
            host::IRON_SWORD,
        ] {
            assert!(
                recipes.all().iter().any(|r| r.id == id),
                "缺少战斗武器配方 {id}"
            );
        }
        let kinds: Vec<_> = Combat.actor_kinds().into_iter().map(|k| k.kind).collect();
        for kind in host::ACTOR_KINDS {
            assert!(kinds.contains(&kind), "缺少生物种类 {kind}");
        }
    }
}
