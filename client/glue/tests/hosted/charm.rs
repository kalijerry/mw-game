//! 戴在饰品槽里的远伸护符：客户端的触及距离跟着服务端背包走。
use super::world;
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;

/// 护符槽是最后一格饰品槽。
const CHARM_SLOT: usize = 5;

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

/// 把快捷栏第 `from` 格和护符槽对换一次（经光标）。
fn swap(b: &mut Stepper, first: SlotOp, then: SlotOp, worn: bool) {
    b.slots(Window::Inventory, &[first, then]).unwrap();
    b.until("饰品槽换好", |b| {
        b.inv.trinkets.get(CHARM_SLOT).is_some() == worn
    })
    .unwrap();
    b.beats(2).unwrap();
}

#[test]
fn a_worn_reach_charm_extends_and_removal_restores() {
    let mut w = world(942);
    let b = &mut w.bench;
    b.hold("charm_reach", 1).unwrap();
    let item = b.items.id("charm_reach").unwrap();
    let from = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .expect("在快捷栏里");
    let base = b.game.player().cfg.reach;
    let hotbar = click(Region::Player, from);
    let charm = click(Region::Trinket, CHARM_SLOT);
    swap(b, hotbar, charm, true);
    assert_eq!(b.game.player().cfg.reach, base + 2.0);
    let hotbar = click(Region::Player, from);
    let charm = click(Region::Trinket, CHARM_SLOT);
    swap(b, charm, hotbar, false);
    assert_eq!(b.game.player().cfg.reach, base);
}
