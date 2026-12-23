//! 副手里的方块照样放得下，扣的是副手那一叠。
use super::{right_click, world};
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;

fn click(region: Region, slot: usize) -> SlotOp {
    SlotOp {
        region,
        kind: KIND_CLICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 0,
    }
}

/// 把背包里那叠 `key` 经光标放进副手格。
fn to_off_hand(b: &mut Stepper, key: &str) {
    let item = b.items.id(key).unwrap();
    let from = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .expect("在快捷栏里");
    b.slots(
        Window::Inventory,
        &[click(Region::Player, from), click(Region::Off, 0)],
    )
    .unwrap();
    b.until("进了副手", |b| {
        b.inv.off_held().is_some_and(|s| s.item == item)
    })
    .unwrap();
}

#[test]
fn a_block_in_the_off_hand_is_placed_while_a_tool_is_held() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("wrench", 1).unwrap();
    b.hold("dirt", 3).unwrap();
    to_off_hand(b, "dirt");
    // `hold` 把快捷栏停在泥土那一格，现在是空的：换回镐。
    b.hold("wrench", 0).unwrap();
    let above = b.at(0, 0, -2);
    b.aim([0.5, 0.0, -1.5]);
    right_click(b, above);
    assert_eq!(b.game.block(above), Some(b.block_id("base:dirt")));
    b.until("副手扣一个", |b| {
        b.inv.off_held().is_some_and(|s| s.count == 2)
    })
    .unwrap();
}
