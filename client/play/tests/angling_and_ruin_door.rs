//! 遗迹封门不可挖开且可右键。钓鱼的用例在 `client/glue/tests/hosted/survival/fishing.rs`。

use mw_play::default_blocks;
use mw_world::{BlockRegistry, UNBREAKABLE};

#[test]
fn ruin_doors_cannot_be_mined_and_are_usable() {
    let reg = default_blocks().unwrap();
    for name in [
        "base:ruin_door_t1",
        "base:ruin_door_t2",
        "base:ruin_door_t3",
    ] {
        let id = reg.lookup(name).unwrap();
        let def = reg.def(id).unwrap();
        assert_eq!(def.break_ms, UNBREAKABLE, "{name} 应不可用镐挖开");
        assert!(def.usable, "{name} 应可右键交互");
    }
}
