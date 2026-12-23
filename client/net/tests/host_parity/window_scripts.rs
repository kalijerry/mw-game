//! 背包、箱子、合成和熔炉窗口里的常用操作。场地同 `scripts.rs`。

use crate::side::{Seen, Side};
use crate::windows::op;
use mw_ui::slot_ops::{
    KIND_CLICK, KIND_CRAFT, KIND_DRAG, KIND_GRID_CLEAR, KIND_LOCK, KIND_PLACE, KIND_QUICK,
    KIND_SORT, KIND_THROW,
};
use mw_ui::slots::Region;
use mw_world::Coord;

const BAG: Region = Region::Player;
const BOX: Region = Region::Machine;
/// 身前两格的台面顶面，以及放在上面那一格朝向玩家的那一面。
const TOP: [f32; 3] = [0.5, 0.0, -1.5];
const FRONT: [f32; 3] = [0.5, 0.5, -1.0];
const ABOVE: [Coord; 3] = [0, 0, -2];

fn done(side: &mut Side) -> Seen {
    side.see_bag();
    std::mem::take(&mut side.seen)
}

pub fn items_move_around_the_bag(side: &mut Side) -> Seen {
    side.hold("stone", 20);
    side.hold("dirt", 5);
    let stone = side.slot_of("stone");
    let free = side.empty_slot();
    // 右键拿起一半，左键放进空格。
    side.slots(&[op(BAG, KIND_CLICK, stone, 1, 0)]);
    side.see_bag();
    side.slots(&[op(BAG, KIND_CLICK, free, 0, 0)]);
    side.see_slot("放下的一半", free);
    // 拿起另一半，向三格平均拖放。
    side.slots(&[op(BAG, KIND_CLICK, stone, 0, 0)]);
    let mut drag = op(BAG, KIND_DRAG, free + 1, 0, 0);
    drag.slot2 = (free + 3) as u16;
    side.slots(&[drag]);
    side.see_slot("拖放第一格", free + 1);
    side.slots(&[op(BAG, KIND_CLICK, stone, 0, 0)]);
    // 双击凑堆、快速移动、整理、锁定。
    side.slots(&[op(BAG, KIND_CLICK, free, 0, 0)]);
    side.slots(&[op(BAG, KIND_CLICK, free, 2, 0)]);
    side.see_bag();
    side.slots(&[op(BAG, KIND_CLICK, free, 0, 0)]);
    side.slots(&[op(BAG, KIND_QUICK, free, 0, 20)]);
    side.see_slot("快速移回快捷栏", 0);
    side.slots(&[op(BAG, KIND_LOCK, 1, 0, 0), op(BAG, KIND_SORT, 0, 0, 0)]);
    side.see_slot("锁定格", 1);
    side.see_slot("整理后首格", 9);
    // 光标上放下两件，再丢出一件。
    side.slots(&[op(BAG, KIND_CLICK, 0, 0, 0)]);
    side.slots(&[op(BAG, KIND_PLACE, free + 5, 0, 2)]);
    side.see_slot("放下两件", free + 5);
    side.slots(&[op(BAG, KIND_THROW, 0, 0, 1)]);
    side.see_bag();
    done(side)
}

pub fn a_chest_takes_and_gives_back(side: &mut Side) -> Seen {
    side.hold("chest", 1);
    side.aim(TOP);
    side.click();
    side.hold("stone", 30);
    side.aim(FRONT);
    side.open_box();
    let stone = side.slot_of("stone");
    // 整格移进去，拿起一半，放两件到另一格，再快速取回。
    side.slots(&[op(BAG, KIND_QUICK, stone, 0, 30)]);
    side.see_box("移进去");
    side.slots(&[op(BOX, KIND_CLICK, 0, 1, 0)]);
    side.see_box("拿起一半");
    side.slots(&[op(BOX, KIND_PLACE, 4, 0, 2)]);
    side.slots(&[op(BOX, KIND_CLICK, 5, 1, 0)]);
    side.see_box("放到别的格");
    side.slots(&[op(BOX, KIND_CLICK, 6, 0, 0)]);
    side.slots(&[op(BOX, KIND_QUICK, 4, 0, 2)]);
    side.see_box("取回两件后");
    side.close_box();
    side.open_box();
    side.see_box("再打开");
    done(side)
}

pub fn planks_and_a_bench_are_crafted(side: &mut Side) -> Seen {
    side.hold("log", 3);
    let logs = side.slot_of("log");
    side.see_bag();
    // 随身 2×2：一根原木出木板。
    side.slots(&[op(BAG, KIND_CLICK, logs, 0, 0)]);
    side.slots(&[op(Region::Grid, KIND_PLACE, 0, 0, 2)]);
    side.slots(&[op(BAG, KIND_CLICK, logs, 0, 0)]);
    let mut craft = op(Region::Result, KIND_CRAFT, 0, 1, 0);
    craft.slot2 = 2;
    side.slots(&[craft]);
    side.see_bag();
    side.see_slot("出木板后", 0);
    // 四块木板摆满出工作台。
    let planks = side.slot_of("plank");
    side.slots(&[op(BAG, KIND_CLICK, planks, 0, 0)]);
    for cell in [0, 1, 3, 4] {
        side.slots(&[op(Region::Grid, KIND_PLACE, cell, 0, 1)]);
    }
    side.slots(&[op(BAG, KIND_CLICK, planks, 0, 0)]);
    craft.button = 0;
    side.slots(&[craft]);
    let free = side.empty_slot();
    side.slots(&[op(BAG, KIND_CLICK, free, 0, 0)]);
    side.see_slot("做出来的", free);
    // 合成格留一件，关窗退回背包。
    side.slots(&[op(BAG, KIND_CLICK, planks, 0, 0)]);
    side.slots(&[op(Region::Grid, KIND_PLACE, 4, 0, 1)]);
    side.slots(&[op(BAG, KIND_CLICK, planks, 0, 0)]);
    side.slots(&[op(Region::Grid, KIND_GRID_CLEAR, 0, 0, 0)]);
    done(side)
}

pub fn a_furnace_smelts_ore(side: &mut Side) -> Seen {
    side.hold("furnace", 1);
    side.aim(TOP);
    side.click();
    side.hold("iron_ore", 2);
    side.hold("coal", 2);
    side.aim(FRONT);
    side.open_box();
    // 先放矿后放煤：没有燃料时不烧，两边看到的一样。
    for (key, cell, label) in [("iron_ore", 0, "放了矿"), ("coal", 2, "")] {
        let from = side.slot_of(key);
        side.slots(&[op(BAG, KIND_CLICK, from, 0, 0)]);
        side.slots(&[op(BOX, KIND_CLICK, cell, 0, 0)]);
        if !label.is_empty() {
            side.see_box(label);
        }
    }
    side.frames(600);
    side.close_box();
    side.open_box();
    side.see_box("烧完");
    side.slots(&[op(BOX, KIND_QUICK, 3, 0, 2)]);
    side.see_box("取走后");
    done(side)
}

pub fn shift_clicking_into_a_furnace(side: &mut Side) -> Seen {
    side.hold("furnace", 1);
    side.aim(TOP);
    side.click();
    side.hold("iron_ore", 2);
    side.hold("coal", 2);
    side.aim(FRONT);
    side.open_box();
    // 整格移进熔炉：矿进原料格，煤进燃料格。
    for key in ["iron_ore", "coal"] {
        let from = side.slot_of(key);
        side.slots(&[op(BAG, KIND_QUICK, from, 0, 2)]);
    }
    side.frames(600);
    side.close_box();
    side.open_box();
    side.see_box("烧完");
    done(side)
}

pub fn a_chest_set_by_command_opens(side: &mut Side) -> Seen {
    side.set(ABOVE, "base:chest");
    side.hold("stone", 3);
    side.aim(FRONT);
    side.open_box();
    let stone = side.slot_of("stone");
    side.slots(&[op(BAG, KIND_QUICK, stone, 0, 3)]);
    side.see_box("移进去");
    done(side)
}
