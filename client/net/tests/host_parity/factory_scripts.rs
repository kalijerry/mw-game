//! 工厂产出。场地同 `scripts.rs`：身前两格横排一条管线。

use crate::side::{Seen, Side};
use crate::windows::op;
use mw_ui::slot_ops::KIND_QUICK;
use mw_ui::slots::Region;

/// 一格朝向玩家那一面的中心。
fn front(x: i32, y: i32) -> [f32; 3] {
    [x as f32 + 0.5, y as f32 + 0.5, -1.0]
}

pub fn a_hand_cranked_pipe_line_moves_items(side: &mut Side) -> Seen {
    let row = [
        "base:chest",
        "base:pipe_extractor",
        "base:pipe_t0",
        "base:pipe_t0",
        "base:chest",
    ];
    for (x, block) in (-2..).zip(row) {
        side.set([x, 0, -2], block);
    }
    side.set([-1, 1, -2], "base:hand_crank");
    side.hold("copper_dust", 20);
    side.aim(front(-2, 0));
    side.open_box();
    let dust = side.slot_of("copper_dust");
    side.slots(&[op(Region::Player, KIND_QUICK, dust, 0, 20)]);
    side.see_box("装进去");
    side.close_box();
    side.aim(front(-1, 1));
    for _ in 0..3 {
        side.click();
        side.frames(40);
    }
    side.frames(100);
    for (x, label) in [(-2, "来源"), (2, "去向")] {
        side.aim(front(x, 0));
        side.open_box();
        side.see_box(label);
        side.close_box();
    }
    side.see_bag();
    std::mem::take(&mut side.seen)
}
