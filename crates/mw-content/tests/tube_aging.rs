//! 真空管老化：八支里出七支，筛掉的一支拆回玻壳，不凭空消失。

use mw_content::shard_blocks::register_shell_blocks;
use mw_content::{default_items, Content};
use mw_world::{BlockRegistry, Registry};

#[test]
fn rejected_tube_returns_its_bulb() {
    let (items, recipes) = default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let content = Content::load_shell(&items, &recipes, &reg).unwrap();
    let id = |key: &str| items.id(key).expect(key).0;
    let aging = recipes
        .all()
        .iter()
        .position(|r| r.id == "shardm_age_tubes")
        .expect("aging recipe") as u32;
    let furnace = reg.lookup("base:furnace_t2").expect("furnace_t2");
    let outputs: Vec<_> = content
        .recipes_for(furnace)
        .iter()
        .filter(|r| r.id == aging)
        .flat_map(|r| r.outputs.clone())
        .collect();
    let want = [(id("vacuum_tube"), 7), (id("tube_bulb"), 1)];
    let got: Vec<_> = outputs.iter().map(|&(i, n)| (i, n)).collect();
    assert_eq!(got, want);
}
