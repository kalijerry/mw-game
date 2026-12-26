//! 农耕包的内容声明：全部来自 `mw-mod-farm::host`，单机与服务端同一份。

use crate::physics::PackPhysics;
use crate::registry::PackContent;
use mw_items::{Catalog, DataError};
use mw_mod_farm::host;
use mw_physics::{MaterialDef, MaterialId};
use mw_world::Registry;

/// 农耕包。
pub(crate) struct Farm;

/// 农耕包独有物品声明（四阶锄已由基础沙盒先登记时使用，避免重复键报错）。
const FARM_UNIQUE_ITEMS_JSON: &str = r#"{
  "items": [
    {"key": "seed_wheat", "name": "小麦种子", "category": "material", "max_stack": 64, "color": 11579472},
    {"key": "produce_wheat", "name": "小麦", "category": "material", "max_stack": 64, "color": 14467160},
    {"key": "bread", "name": "面包", "category": "other", "max_stack": 64, "color": 13146700, "food": {"satiety": 5, "groups": ["grain"]}},
    {"key": "crop_stick", "name": "作物架", "category": "material", "max_stack": 64, "color": 10516544},
    {"key": "compost", "name": "堆肥", "category": "material", "max_stack": 64, "color": 6045747},
    {"key": "sapling_oak", "name": "橡树苗", "category": "material", "max_stack": 64, "color": 5212224},
    {"key": "sapling_birch", "name": "桦树苗", "category": "material", "max_stack": 64, "color": 7323722},
    {"key": "sapling_pine", "name": "松树苗", "category": "material", "max_stack": 64, "color": 3107386},
    {"key": "sapling_steam", "name": "蒸汽树苗", "category": "material", "max_stack": 64, "color": 10135722}
  ]
}"#;

/// 农耕包独有配方声明（四阶锄已由基础沙盒先登记时使用，避免重复配方报错）。
const FARM_UNIQUE_RECIPES_JSON: &str = r#"{
  "recipes": [
    {
      "id": "seed_wheat_from_wheat",
      "station": "hand",
      "shapeless": ["produce_wheat"],
      "output": {"item": "seed_wheat", "count": 2}
    },
    {
      "id": "crop_stick",
      "station": "hand",
      "shapeless": ["stick", "stick"],
      "output": {"item": "crop_stick", "count": 1}
    },
    {
      "id": "bread",
      "station": "workbench",
      "shape": ["WWW"],
      "key": {"W": "produce_wheat"},
      "output": {"item": "bread", "count": 1}
    },
    {
      "id": "compost",
      "station": "hand",
      "shapeless": ["fiber", "fiber", "fiber", "fiber"],
      "output": {"item": "compost", "count": 1}
    }
  ]
}"#;

impl PackContent for Farm {
    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        host::register_blocks(registry)
    }

    fn ensure_blocks(&self, registry: &mut Registry) -> Result<usize, String> {
        host::ensure_blocks(registry)
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        let hoes_present = [host::WOODEN_HOE, "stone_hoe", "copper_hoe", "iron_hoe"]
            .iter()
            .all(|k| catalog.has_item(k));
        if hoes_present {
            catalog.append(FARM_UNIQUE_ITEMS_JSON, FARM_UNIQUE_RECIPES_JSON)
        } else {
            catalog.append(host::FARM_ITEMS_JSON, host::FARM_RECIPES_JSON)
        }
    }

    fn physics(&self) -> PackPhysics {
        // 只给实心耕地绑定地面材质；作物是非实心方块，不登记支撑材质以免产生假支撑。
        let farmland_id = MaterialId("base:farmland".to_owned());
        PackPhysics {
            materials: vec![(
                farmland_id.clone(),
                MaterialDef {
                    static_friction: 0.95,
                    kinetic_friction: 0.85,
                    restitution: 0.0,
                },
            )],
            block_materials: vec![(host::FARMLAND_BLOCK.to_owned(), farmland_id)],
            block_physics: Vec::new(),
            pair_overrides: Vec::new(),
        }
    }
}
