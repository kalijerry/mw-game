//! 底座四幕主线方块、物品、配方与掉落规则校验。

use mw_items::{ArmorSlot, Grid, ItemId, ItemStack, ToolKind as ItemToolKind};
use mw_sandbox::blocks::register_basic_blocks;
use mw_sandbox::enchant::register_enchant_blocks;
use mw_sandbox::mainline_blocks::{
    register_mainline_blocks, CINDER_PORTAL, MAINLINE_BLOCKS, ORE_DEEP_CRYSTAL, RETURN_PORTAL,
    RIFT_STONE, SANCTUM_BRICK, SANCTUM_CRYSTAL, SANCTUM_PEDESTAL, SANCTUM_PEDESTAL_LIT,
    SANCTUM_PORTAL,
};
use mw_sandbox::mapping::{
    block_for_item, drop_for_block, drop_rule_for_block, is_no_drop, item_for_block, DropRule,
};
use mw_sandbox::{builtin, THEMES};
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, ToolKind, UNBREAKABLE};

const MAINLINE_ITEMS: [&str; 14] = [
    "deep_crystal",
    "crystal_pick",
    "crystal_sword",
    "crystal_helmet",
    "crystal_chestplate",
    "crystal_leggings",
    "crystal_boots",
    "rift_stone",
    "rift_igniter",
    "cinder_shard",
    "rift_dust",
    "sanctum_locator",
    "sanctum_key",
    "sanctum_trophy",
];

fn put(g: &mut Grid, items: &mw_items::ItemRegistry, cells: &[(usize, &str)]) {
    for &(idx, key) in cells {
        g.cells
            .set(idx, Some(ItemStack::new(items.id(key).unwrap(), 1)));
    }
}

#[test]
fn mainline_blocks_append_after_existing_and_keep_ids_stable() {
    let mut reg = Registry::new();
    let mut terrain = BlockDef::solid("base:stone", 1);
    terrain.textures[3] = 7;
    reg.register(terrain).unwrap();
    let basic = register_basic_blocks(&mut reg).unwrap();
    let enchant = register_enchant_blocks(&mut reg).unwrap();
    let before_len = reg.len();
    let ids = register_mainline_blocks(&mut reg).unwrap();

    assert_eq!(ids.len(), MAINLINE_BLOCKS.len());
    assert_eq!(reg.len(), before_len + MAINLINE_BLOCKS.len());
    // 前序基础与附魔方块编号零偏移。
    assert_eq!(basic[0], BlockId(2));
    assert_eq!(
        enchant[0].0,
        basic.last().unwrap().0 + 1,
        "附魔方块紧接基础方块"
    );
    assert_eq!(ids[0].0, before_len as u32);
    for (offset, (&id, &name)) in ids.iter().zip(&MAINLINE_BLOCKS).enumerate() {
        assert_eq!(id, BlockId(before_len as u32 + offset as u32));
        assert_eq!(reg.def(id).unwrap().name, name);
    }

    let check = |name: &str| reg.def(reg.lookup(name).unwrap()).unwrap();
    let ore = check(ORE_DEEP_CRYSTAL);
    assert_eq!(ore.break_ms, 4_000);
    assert_eq!(ore.harvest.unwrap().kind, ToolKind::Pickaxe);
    assert_eq!(ore.harvest.unwrap().min_tier, 3);
    assert!(ore.solid && ore.opaque && !ore.translucent && !ore.usable);

    let rift = check(RIFT_STONE);
    assert_eq!(rift.break_ms, 6_000);
    assert_eq!(rift.harvest.unwrap().kind, ToolKind::Pickaxe);
    assert_eq!(rift.harvest.unwrap().min_tier, 4);

    for (portal, level, color) in [
        (CINDER_PORTAL, 12, [0xff, 0x6e, 0x2a]),
        (SANCTUM_PORTAL, 13, [0x7b, 0x5c, 0xff]),
        (RETURN_PORTAL, 14, [0xe8, 0xf4, 0xff]),
    ] {
        let def = check(portal);
        assert!(!def.solid && !def.opaque && def.translucent, "{portal}");
        assert_eq!(def.break_ms, UNBREAKABLE, "{portal}");
        assert_eq!((def.emission, def.emission_color), (level, color));
    }

    let brick = check(SANCTUM_BRICK);
    assert!(brick.solid && brick.opaque && brick.break_ms == UNBREAKABLE);

    let ped = check(SANCTUM_PEDESTAL);
    assert!(ped.solid && ped.opaque && ped.usable && ped.break_ms == UNBREAKABLE);

    let lit = check(SANCTUM_PEDESTAL_LIT);
    assert!(lit.solid && lit.opaque && !lit.usable && lit.break_ms == UNBREAKABLE);
    assert_eq!((lit.emission, lit.emission_color), (11, [0x66, 0xe0, 0xff]));

    let crystal = check(SANCTUM_CRYSTAL);
    assert!(crystal.solid && !crystal.opaque && crystal.break_ms < UNBREAKABLE);
    assert_eq!(
        (crystal.emission, crystal.emission_color),
        (15, [0xc0, 0x84, 0xfc])
    );

    assert!(register_mainline_blocks(&mut reg).is_err());
    assert_eq!(reg.len(), before_len + MAINLINE_BLOCKS.len());
}

#[test]
fn mainline_theme_appends_items_and_recipes_without_shifting_prefix() {
    assert_eq!(THEMES[22].0, "mainline");
    let (items, recipes) = builtin().unwrap();
    let known: Vec<&str> = include_str!("known_items.txt").lines().collect();
    for (idx, key) in known.iter().take(12).enumerate() {
        assert_eq!(items.get(ItemId(idx as u32)).key, *key);
    }

    // 主线之前的 22 个主题共 275 件物品。新工具接在主线之后。
    const MAINLINE_START: usize = 275;
    for (offset, key) in MAINLINE_ITEMS.iter().enumerate() {
        let id = items.id(key).unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(id.0 as usize, MAINLINE_START + offset);
    }

    let pick = items.get(items.id("crystal_pick").unwrap());
    let pick_spec = pick.tool.unwrap();
    assert_eq!(pick_spec.kind, ItemToolKind::Pickaxe);
    assert_eq!(pick_spec.tier, 4);
    assert_eq!(pick_spec.speed_pct, 800);
    assert_eq!(pick_spec.max_durability, 1_000);

    let sword = items.get(items.id("crystal_sword").unwrap());
    assert_eq!(sword.max_stack, 1);
    assert_eq!(sword.durability, Some(1_000));
    assert!(sword.tool.is_none());

    for (key, slot, defense) in [
        ("crystal_helmet", ArmorSlot::Head, 3),
        ("crystal_chestplate", ArmorSlot::Chest, 8),
        ("crystal_leggings", ArmorSlot::Legs, 6),
        ("crystal_boots", ArmorSlot::Boots, 3),
    ] {
        let def = items.get(items.id(key).unwrap());
        let armor = def.armor.unwrap();
        assert_eq!(armor.slot, slot);
        assert_eq!(armor.defense, defense);
        assert_eq!(armor.toughness, 3);
    }

    let mut pick_grid = Grid::new(3, 3);
    put(
        &mut pick_grid,
        &items,
        &[
            (0, "deep_crystal"),
            (1, "deep_crystal"),
            (2, "deep_crystal"),
            (4, "stick"),
            (7, "stick"),
        ],
    );
    assert_eq!(pick_grid.find(&recipes).unwrap().id, "crystal_pick");

    let mut sword_grid = Grid::new(3, 3);
    put(
        &mut sword_grid,
        &items,
        &[(1, "deep_crystal"), (4, "deep_crystal"), (7, "stick")],
    );
    assert_eq!(sword_grid.find(&recipes).unwrap().id, "crystal_sword");

    let mut igniter_grid = Grid::new(3, 3);
    put(
        &mut igniter_grid,
        &items,
        &[(0, "iron_ingot"), (1, "deep_crystal")],
    );
    assert_eq!(igniter_grid.find(&recipes).unwrap().id, "rift_igniter");

    let mut locator_grid = Grid::new(3, 3);
    put(
        &mut locator_grid,
        &items,
        &[(0, "cinder_shard"), (1, "rift_dust")],
    );
    assert_eq!(locator_grid.find(&recipes).unwrap().id, "sanctum_locator");

    let mut key_grid = Grid::new(3, 3);
    put(
        &mut key_grid,
        &items,
        &[(0, "cinder_shard"), (1, "deep_crystal"), (2, "rift_dust")],
    );
    assert_eq!(key_grid.find(&recipes).unwrap().id, "sanctum_key");

    for rid in [
        "crystal_helmet",
        "crystal_chestplate",
        "crystal_leggings",
        "crystal_boots",
    ] {
        assert!(
            recipes.all().iter().any(|r| r.id == rid),
            "missing recipe {rid}"
        );
    }
}

#[test]
fn mainline_drop_and_no_drop_rules_hold() {
    let (items, _) = builtin().unwrap();
    let mut blocks = Registry::new();
    register_mainline_blocks(&mut blocks).unwrap();

    assert_eq!(
        item_for_block(&items, ORE_DEEP_CRYSTAL).as_deref(),
        Some("deep_crystal")
    );
    assert_eq!(
        drop_for_block(&items, ORE_DEEP_CRYSTAL).as_deref(),
        Some("deep_crystal")
    );
    assert_eq!(block_for_item(&blocks, "deep_crystal"), None);

    assert_eq!(
        drop_for_block(&items, RIFT_STONE).as_deref(),
        Some("rift_stone")
    );
    assert_eq!(
        block_for_item(&blocks, "rift_stone").as_deref(),
        Some(RIFT_STONE)
    );

    for name in [
        CINDER_PORTAL,
        SANCTUM_PEDESTAL_LIT,
        SANCTUM_PORTAL,
        SANCTUM_CRYSTAL,
        RETURN_PORTAL,
    ] {
        assert!(is_no_drop(name), "{name}");
        assert_eq!(drop_rule_for_block(&items, name), DropRule::None, "{name}");
        assert_eq!(drop_for_block(&items, name), None, "{name}");
    }

    // 即使物品表里存在 `sanctum_pedestal`，`_lit` 变体也必须被显式无掉落拦截。
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    catalog
        .append(
            r#"{"items":[{"key":"sanctum_pedestal","name":"门座","category":"block","max_stack":64,"color":1}]}"#,
            r#"{"recipes":[]}"#,
        )
        .unwrap();
    let extended = catalog.build().unwrap().0;
    assert_eq!(
        drop_rule_for_block(&extended, SANCTUM_PEDESTAL_LIT),
        DropRule::None
    );
    assert_eq!(drop_for_block(&extended, SANCTUM_PEDESTAL_LIT), None);
}
