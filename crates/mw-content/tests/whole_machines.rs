//! 整件设备的主题顺序同时决定方块、物品和装配配方的登记顺序。

use mw_content::whole_machines::{goods_keys, machine_keys, register_blocks};
use mw_world::{BlockRegistry, Registry};

#[test]
fn blocks_items_and_assembly_recipes_follow_the_same_topics() {
    let mut world = Registry::new();
    let ids = register_blocks(&mut world).unwrap();
    let blocks: Vec<_> = ids
        .iter()
        .map(|&id| world.def(id).unwrap().name.to_string())
        .collect();
    let names: Vec<_> = machine_keys().map(|k| format!("base:{k}")).collect();
    assert_eq!(blocks, names);
    assert!(register_blocks(&mut world).unwrap().is_empty());

    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    let expected: Vec<_> = goods_keys().chain(machine_keys()).collect();
    let start = items.id(expected[0]).unwrap().0 as usize;
    let actual: Vec<_> = items
        .ids()
        .skip(start)
        .take(expected.len())
        .map(|id| items.get(id).key.as_str())
        .collect();
    assert_eq!(actual, expected);

    let assembly: Vec<_> = machine_keys().map(|k| format!("shardm_line_{k}")).collect();
    let all = recipes.all();
    let first = all.iter().position(|r| r.id == assembly[0]).unwrap();
    for (offset, (key, recipe)) in machine_keys().zip(assembly).enumerate() {
        let row = &all[first + offset];
        assert_eq!(row.id, recipe);
        assert_eq!(row.output.item, items.id(key).unwrap());
    }
}
