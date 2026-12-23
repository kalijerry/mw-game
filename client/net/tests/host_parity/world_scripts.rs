//! 放下东西之后世界自己会变的玩法，和几样手持工具、载具。

use crate::side::{Seen, Side};

const TOP: [f32; 3] = [0.5, 0.0, -1.5];
const ABOVE: [i32; 3] = [0, 0, -2];

fn done(side: &mut Side) -> Seen {
    side.see_bag();
    std::mem::take(&mut side.seen)
}

pub fn poured_water_spreads(side: &mut Side) -> Seen {
    side.hold("bucket_water", 1);
    side.aim(TOP);
    side.click();
    side.settle();
    side.settle();
    side.see_block("倒水处", ABOVE);
    side.see_block("左边", [-1, 0, -2]);
    side.see_block("右边", [1, 0, -2]);
    done(side)
}

pub fn a_wrench_turns_stairs(side: &mut Side) -> Seen {
    side.hold("plank_stairs", 1);
    side.aim(TOP);
    side.click();
    side.see_block("放下后", ABOVE);
    side.hold("tool_wrench", 1);
    side.aim([0.5, 0.3, -1.5]);
    side.click();
    side.see_block("扳一下", ABOVE);
    done(side)
}

pub fn a_boat_is_put_on_water_and_taken_back(side: &mut Side) -> Seen {
    for dx in -1..=1 {
        for dz in -3..=-2 {
            side.set([dx, -2, dz], "base:stone");
            side.set([dx, -1, dz], "base:water");
        }
    }
    side.hold("boat", 1);
    side.aim([0.5, -0.2, -1.8]);
    side.click();
    side.settle();
    side.see_count("boat");
    // 左键收起。
    side.aim([0.5, 0.1, -1.8]);
    side.attack();
    side.see_count("boat");
    done(side)
}

pub fn falling_into_a_pit_hurts(side: &mut Side) -> Seen {
    // 身前挖一口六格深的井，走进去。从上往下挖：井壁里的天然沙砾自下而上挖会掉进井里。
    for dy in (-7..=-1).rev() {
        side.set([0, dy, -1], "base:air");
    }
    side.set([0, -8, -1], "base:stone");
    side.aim([0.5, 1.6, -6.0]);
    side.walk(12);
    // 血量经通知通道下发，再等一会儿。
    side.settle();
    side.settle();
    side.see_health();
    done(side)
}

pub fn water_catches_a_fall(side: &mut Side) -> Seen {
    for dy in (-7..=-1).rev() {
        side.set([0, dy, -1], "base:air");
    }
    side.set([0, -9, -1], "base:stone");
    side.set([0, -8, -1], "base:water");
    side.aim([0.5, 1.6, -6.0]);
    side.walk(12);
    // 血量经通知通道下发，再等一会儿。
    side.settle();
    side.settle();
    side.see_health();
    done(side)
}
