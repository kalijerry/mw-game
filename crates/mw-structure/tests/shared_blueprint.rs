//! 大蓝图在进程里只建一份，编号不同的方块表各认各的。

use mw_structure::gyro_forge_blueprint::GYRO_FORGE_CONTROLLER;
use mw_structure::SharedBlueprint;
use mw_world::{BlockDef, BlockRegistry, Registry};

#[test]
fn a_block_table_without_the_blocks_gets_no_giants() {
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid(GYRO_FORGE_CONTROLLER, 1))
        .unwrap();
    assert!(SharedBlueprint::giants(&blocks).is_empty());
}
