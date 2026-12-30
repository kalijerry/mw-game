//! 纯底座实用方块（炼矿炉、烤食炉、锻砧）登记顺序、去重与配方验证。

use mw_items::{Catalog, ItemId};
use mw_sandbox::blocks::register_basic_blocks;
use mw_sandbox::mapping::block_for_item;
use mw_sandbox::utility_blocks::{
    register_utility_blocks, ANVIL, BLAST_FURNACE, SMOKER, UTILITY_BLOCKS,
};
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, ToolKind};

#[test]
fn utility_blocks_append_without_shifting_existing_ids() {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let basic = register_basic_blocks(&mut reg).unwrap();
    let before = reg.len();

    let added = register_utility_blocks(&mut reg).unwrap();
    assert_eq!(added.len(), UTILITY_BLOCKS.len());
    assert_eq!(reg.len(), before + UTILITY_BLOCKS.len());
    for (i, &name) in UTILITY_BLOCKS.iter().enumerate() {
        let id = BlockId(before as u32 + i as u32);
        assert_eq!(added[i], id);
        assert_eq!(reg.lookup(name), Some(id));
        let def = reg.def(id).unwrap();
        assert!(def.solid && def.usable, "{name}");
        assert_eq!(def.harvest.unwrap().kind, ToolKind::Pickaxe, "{name}");
    }
    assert_eq!(reg.lookup("base:furnace"), Some(basic[9]));
    // 熄灭态炉具默认不发光，燃烧态变体由 register_furnace_lit_blocks 单独登记发光。
    assert_eq!(reg.emission(added[0]), 0);
    assert_eq!(reg.emission(added[1]), 0);
    assert_eq!(reg.emission(added[2]), 0);
    assert!(!reg.def(added[2]).unwrap().opaque);
    let lit = mw_sandbox::utility_blocks::register_furnace_lit_blocks(&mut reg).unwrap();
    assert_eq!(lit.len(), 3);
    assert!(lit.iter().all(|&id| reg.emission(id) > 0));
}

#[test]
fn utility_blocks_skip_already_registered_anvil() {
    let mut reg = Registry::new();
    let anvil_existing = reg.register(BlockDef::solid(ANVIL, 5)).unwrap();
    let added = register_utility_blocks(&mut reg).unwrap();
    assert_eq!(added.len(), 2);
    assert_eq!(reg.lookup(ANVIL), Some(anvil_existing));
    assert!(reg.lookup(BLAST_FURNACE).is_some());
    assert!(reg.lookup(SMOKER).is_some());
    assert!(register_utility_blocks(&mut reg).unwrap().is_empty());
}

#[test]
fn utility_items_follow_shield_and_dedup_anvil() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    assert_eq!(items.id("shield_wood"), Some(ItemId(325)));
    assert_eq!(items.id("blast_furnace"), Some(ItemId(326)));
    assert_eq!(items.id("smoker"), Some(ItemId(327)));
    assert_eq!(items.id("anvil"), Some(ItemId(328)));

    for key in ["blast_furnace", "smoker", "anvil"] {
        let id = items.id(key).unwrap();
        assert_eq!(recipes.makers(id).len(), 1, "{key}");
    }

    let mut reg = Registry::new();
    register_basic_blocks(&mut reg).unwrap();
    register_utility_blocks(&mut reg).unwrap();
    assert_eq!(
        block_for_item(&reg, "blast_furnace").as_deref(),
        Some(BLAST_FURNACE)
    );
    assert_eq!(block_for_item(&reg, "smoker").as_deref(), Some(SMOKER));
    assert_eq!(block_for_item(&reg, "anvil").as_deref(), Some(ANVIL));

    // 模拟工厂包已提前提供 anvil：收尾应跳过 anvil，且重复收尾幂等。
    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let anvil_json = include_str!("../data/themes/anvil.json");
    catalog.append(anvil_json, anvil_json).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    let (mixed, mixed_recipes) = catalog.build().unwrap();
    assert_eq!(mixed.len(), items.len());
    assert_eq!(mixed_recipes.makers(mixed.id("anvil").unwrap()).len(), 1);
}
