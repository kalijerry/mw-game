//! 换格和右键落在同一帧：服务端要按换过去的那一格放。

use crate::{world, World};
use mw_player::FrameInput;

/// 手上原来是 `before`，一帧里换到石头并右键，返回放出来的方块是不是石头。
fn switch_and_place(before: &str) -> bool {
    let mut w: World = world(7);
    let b = &mut w.bench;
    b.hold("stone", 4).unwrap();
    b.hold(before, 4).unwrap();
    let item = b.items.id("stone").unwrap();
    let slot = (0..9).find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item));
    b.aim([0.5, 0.0, -1.5]);
    b.frame(FrameInput {
        slot_key: slot,
        use_pressed: true,
        use_held: true,
        ..Default::default()
    });
    b.settle().unwrap();
    b.beats(3).unwrap();
    let at = b.at(0, 0, -2);
    b.sync(at).unwrap();
    b.game.block(at) == Some(b.block_id("base:stone"))
}

#[test]
fn switching_from_a_tool_and_clicking_at_once_places_the_new_item() {
    assert!(switch_and_place("stick"));
}

#[test]
fn switching_from_another_block_does_not_place_the_old_one() {
    assert!(switch_and_place("plank"));
}
