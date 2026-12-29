//! 纯底座便携储物主题物品、16 色染色配方与方块登记测试。

use mw_items::{Grid, ItemId, ItemStack, STORAGE_COLORS};
use mw_sandbox::blocks::register_basic_blocks;
use mw_sandbox::mapping::{block_for_item, item_for_block};
use mw_sandbox::storage_blocks::{
    is_bound_chest_block, is_portable_box_block, portable_box_blocks, register_storage_blocks,
    BOUND_CHEST, PORTABLE_BOX,
};
use mw_world::{BlockRegistry, Registry, ToolKind};

#[test]
fn storage_blocks_append_idempotently_and_map_bidirectionally() {
    let mut reg = Registry::new();
    reg.register(mw_world::BlockDef::solid("base:stone", 1))
        .unwrap();
    let basic = register_basic_blocks(&mut reg).unwrap();
    let before = reg.len();

    let added = register_storage_blocks(&mut reg).unwrap();
    assert_eq!(added.len(), 1 + STORAGE_COLORS.len() + 1);
    assert_eq!(reg.lookup("base:chest"), Some(basic[10]));
    assert!(register_storage_blocks(&mut reg).unwrap().is_empty());

    for name in portable_box_blocks() {
        assert!(is_portable_box_block(&name));
        let item = name.strip_prefix("base:").unwrap();
        assert_eq!(block_for_item(&reg, item).as_deref(), Some(name.as_str()));
        let id = reg.lookup(&name).unwrap();
        let def = reg.def(id).unwrap();
        assert!(def.solid && def.opaque && def.usable);
        assert!(def.harvest.is_none());
    }
    assert!(is_bound_chest_block(BOUND_CHEST));
    assert!(!is_bound_chest_block(PORTABLE_BOX));
    assert_eq!(
        block_for_item(&reg, "bound_chest").as_deref(),
        Some(BOUND_CHEST)
    );
    let bound_def = reg.def(reg.lookup(BOUND_CHEST).unwrap()).unwrap();
    assert!(bound_def.solid && bound_def.usable && bound_def.emission > 0);
    assert_eq!(bound_def.harvest.unwrap().kind, ToolKind::Pickaxe);
    assert_eq!(reg.len(), before + added.len());
}

#[test]
fn portable_storage_theme_keeps_legacy_ids_and_crafts_all_variants() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    // 末尾新主题不得插入历史工具组与实用方块之间，或挪动既有末尾主题编号。
    let shield = items.id("shield_wood").unwrap().0;
    assert_eq!(items.id("blast_furnace"), Some(ItemId(shield + 1)));
    assert_eq!(items.id("smoker"), Some(ItemId(shield + 2)));
    assert_eq!(items.id("anvil"), Some(ItemId(shield + 3)));
    assert!(items.id("note_block").unwrap().0 < items.id("bundle").unwrap().0);

    assert_eq!(
        item_for_block(&items, PORTABLE_BOX).as_deref(),
        Some("portable_box")
    );
    assert_eq!(
        item_for_block(&items, BOUND_CHEST).as_deref(),
        Some("bound_chest")
    );

    for key in ["bundle", "portable_box", "bound_chest"] {
        let id = items.id(key).unwrap();
        assert_eq!(recipes.makers(id).len(), 1, "{key}");
    }
    for color in STORAGE_COLORS {
        for prefix in ["bundle", "portable_box"] {
            let key = format!("{prefix}_{color}");
            let id = items.id(&key).unwrap();
            assert_eq!(items.get(id).max_stack, 1, "{key}");
            assert_eq!(recipes.makers(id).len(), 1, "{key}");
        }
    }

    // 实测纯底座合成收纳袋（木棍 + 植物纤维）。
    let mut g = Grid::new(3, 3);
    g.cells
        .set(1, Some(ItemStack::new(items.id("stick").unwrap(), 1)));
    for slot in [3, 5, 7] {
        g.cells
            .set(slot, Some(ItemStack::new(items.id("fiber").unwrap(), 1)));
    }
    assert_eq!(
        g.craft_once(&items, &recipes),
        Some(ItemStack::new(items.id("bundle").unwrap(), 1))
    );
}
