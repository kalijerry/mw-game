//! 每一种装东西的方块都得能用右键打开：单机和联机都只对可使用的方块开窗。

use mw_world::BlockRegistry;

#[test]
fn every_container_block_opens_on_right_click() {
    let registry = mw_play::default_blocks().unwrap();
    let shut: Vec<_> = [
        "base:chest",
        "base:crafter",
        "base:work_depot",
        "base:hopper",
        "base:hopper_east",
        "base:hopper_south",
        "base:hopper_west",
        "base:hopper_floor",
        "base:drawer_1",
        "base:buffer_chest_t0",
        "base:dock_out",
        "base:dock_in",
    ]
    .into_iter()
    .filter(|name| {
        registry
            .lookup(name)
            .is_some_and(|id| !registry.is_usable(id))
    })
    .collect();
    assert!(shut.is_empty(), "右键打不开：{shut:?}");
}
