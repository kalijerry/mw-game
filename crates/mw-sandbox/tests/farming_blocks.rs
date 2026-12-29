//! 纯底座农耕、林木与堆肥方块及物品补缺测试。

use mw_sandbox::blocks::register_basic_blocks;
use mw_sandbox::farming_blocks::{
    register_farming_blocks, BASE_CROPS, BASE_SAPLINGS, COMPOSTER, FARMLAND, FLORA_KELP,
    GLOW_BERRY_VINE, GLOW_BERRY_VINE_LIT, MOSS_BLOCK, MYCELIUM, TRUNK_FUNGUS, TRUNK_FUNGUS_LARGE,
};
use mw_sandbox::mapping::block_for_item;
use mw_world::{BlockDef, BlockRegistry, Registry};

#[test]
fn farming_blocks_append_without_shifting_existing_ids_and_skip_present() {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let basic = register_basic_blocks(&mut reg).unwrap();
    let before = reg.len();

    let added = register_farming_blocks(&mut reg).unwrap();
    assert!(!added.is_empty());
    assert_eq!(reg.lookup("base:furnace"), Some(basic[9]));
    assert!(reg.lookup(FARMLAND).unwrap().0 as usize >= before);
    assert!(reg.lookup(COMPOSTER).is_some());
    assert!(reg.lookup(MYCELIUM).is_some());
    assert!(reg.lookup(MOSS_BLOCK).is_some());
    assert!(reg.lookup(GLOW_BERRY_VINE).is_some());
    assert!(reg.emission(reg.lookup(GLOW_BERRY_VINE_LIT).unwrap()) > 0);
    assert!(reg.lookup(FLORA_KELP).is_some());
    assert!(reg.lookup(TRUNK_FUNGUS).is_some());
    assert!(reg.lookup(TRUNK_FUNGUS_LARGE).is_some());
    for crop in BASE_CROPS {
        for s in 1..=4 {
            assert!(reg.lookup(&format!("base:crop_{crop}_s{s}")).is_some());
        }
    }
    for sapling in BASE_SAPLINGS {
        assert!(reg.lookup(sapling).is_some());
    }
    // 幂等：重复登记不再新增。
    assert!(register_farming_blocks(&mut reg).unwrap().is_empty());

    assert_eq!(
        block_for_item(&reg, "composter").as_deref(),
        Some(COMPOSTER)
    );
    assert_eq!(
        block_for_item(&reg, "moss_block").as_deref(),
        Some(MOSS_BLOCK)
    );
    assert_eq!(block_for_item(&reg, "mycelium").as_deref(), Some(MYCELIUM));
}

#[test]
fn farming_items_and_recipes_exist_in_pure_base() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    for key in [
        "composter",
        "bone",
        "bone_meal",
        "seed_wheat",
        "produce_wheat",
        "bread",
        "seed_carrot",
        "seed_potato",
        "seed_beet",
        "seed_pumpkin",
        "seed_melon",
        "seed_cane",
        "seed_bamboo",
        "glow_berry",
        "kelp",
        "moss_block",
        "mycelium",
        "trunk_fungus",
        "sapling_oak",
        "sapling_giant",
        "sapling_palm",
    ] {
        assert!(items.id(key).is_some(), "missing base item {key}");
    }
    for item in ["composter", "bone_meal", "seed_wheat", "bread"] {
        let id = items.id(item).unwrap();
        assert!(!recipes.makers(id).is_empty(), "missing recipe for {item}");
    }
}

#[test]
fn combat_only_bone_does_not_collide_when_appending_bone_meal() {
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let combat_bone = r#"{"items":[{"key":"bone","name":"骨","category":"material","max_stack":64,"color":15262416}]}"#;
    catalog.append(combat_bone, r#"{"recipes":[]}"#).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    let (items, recipes) = catalog.build().unwrap();
    assert!(items.id("bone").is_some());
    assert!(items.id("bone_meal").is_some());
    assert!(!recipes.makers(items.id("bone_meal").unwrap()).is_empty());
}
