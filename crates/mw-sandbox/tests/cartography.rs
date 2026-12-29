//! 制图台、物品展示框、磁石、8 色旗帜与随身探索仪表的配方和方块登记测试。

use mw_items::{Grid, ItemStack};
use mw_sandbox::cartography::{
    banner_info, is_cartography_table, is_display_frame, is_lodestone, register_cartography_blocks,
    CartographyOp, BANNERS, CARTOGRAPHY_TABLE, DISPLAY_FRAME, LODESTONE,
};
use mw_world::{BlockRegistry, Registry};

#[test]
fn cartography_blocks_register_without_conflict_and_identify_correctly() {
    let mut reg = Registry::new();
    let added = register_cartography_blocks(&mut reg).unwrap();
    assert!(!added.is_empty());
    assert!(reg.lookup(CARTOGRAPHY_TABLE).is_some());
    assert!(reg.lookup(DISPLAY_FRAME).is_some());
    assert!(reg.lookup(LODESTONE).is_some());
    for (name, label, _) in BANNERS {
        assert!(reg.lookup(name).is_some());
        assert_eq!(banner_info(name).map(|(_, l)| l), Some(label));
    }
    assert!(is_cartography_table(CARTOGRAPHY_TABLE));
    assert!(is_lodestone(LODESTONE));
    assert!(is_display_frame(DISPLAY_FRAME));
    assert!(is_display_frame("base:display_frame:east"));
    // 幂等重复登记不会报错或重复增加。
    assert!(register_cartography_blocks(&mut reg).unwrap().is_empty());
}

#[test]
fn cartography_recipes_craft_pure_base_with_echo_shard_recovery_compass() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let stack = |k: &str| ItemStack::new(items.id(k).unwrap(), 1);
    let craft = |w: usize, h: usize, cells: &[Option<&str>]| {
        let mut grid = Grid::new(w, h);
        for (i, c) in cells.iter().enumerate() {
            if let Some(k) = c {
                grid.cells.set(i, Some(stack(k)));
            }
        }
        grid.craft_once(&items, &recipes).unwrap()
    };
    let paper = craft(3, 1, &[Some("fiber"), Some("fiber"), Some("fiber")]);
    assert_eq!((paper.item, paper.count), (items.id("paper").unwrap(), 3));

    let compass = craft(
        3,
        3,
        &[
            None,
            Some("iron_ingot"),
            None,
            Some("iron_ingot"),
            Some("quartz"),
            Some("iron_ingot"),
            None,
            Some("iron_ingot"),
            None,
        ],
    );
    assert_eq!(compass.item, items.id("compass").unwrap());

    let recovery = craft(
        3,
        3,
        &[
            Some("echo_shard"),
            Some("echo_shard"),
            Some("echo_shard"),
            Some("echo_shard"),
            Some("compass"),
            Some("echo_shard"),
            Some("echo_shard"),
            Some("echo_shard"),
            Some("echo_shard"),
        ],
    );
    assert_eq!(recovery.item, items.id("recovery_compass").unwrap());

    let clock = craft(
        3,
        3,
        &[
            None,
            Some("copper_ingot"),
            None,
            Some("copper_ingot"),
            Some("quartz"),
            Some("copper_ingot"),
            None,
            Some("copper_ingot"),
            None,
        ],
    );
    assert_eq!(clock.item, items.id("clock").unwrap());

    let spyglass = craft(
        1,
        3,
        &[Some("quartz"), Some("copper_ingot"), Some("copper_ingot")],
    );
    assert_eq!(spyglass.item, items.id("spyglass").unwrap());

    let empty_map = craft(
        3,
        3,
        &[
            Some("paper"),
            Some("paper"),
            Some("paper"),
            Some("paper"),
            Some("compass"),
            Some("paper"),
            Some("paper"),
            Some("paper"),
            Some("paper"),
        ],
    );
    assert_eq!(empty_map.item, items.id("empty_map").unwrap());

    assert_eq!(
        CartographyOp::from_verb(CartographyOp::Clone.as_verb()),
        Some(CartographyOp::Clone)
    );
    assert_eq!(CartographyOp::Lock.material_key(), "glass_pane");
}
