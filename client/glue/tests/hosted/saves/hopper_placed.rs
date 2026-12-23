//! 刚放下的漏斗不用等下一拍就存盘，重开后照样搬货。
use crate::{view, world, World};
use mw_mod_containers::Containers;
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

fn ore_in(b: &mut Stepper, at: BlockPos) -> u32 {
    let data = b.chest(at).unwrap().expect("那里是容器");
    let all = Containers::decode(&data, b.items.clone()).unwrap();
    let slots = all.get([at.x, at.y, at.z]).unwrap().keyed();
    let ore = slots.into_iter().flatten();
    ore.filter(|(k, _)| k.item == "copper_ore")
        .map(|(_, n)| n)
        .sum()
}

#[test]
fn a_hopper_placed_right_before_a_save_works_after_reopening() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.set([-2, 0, 0], "base:chest").unwrap();
    b.set([-2, 2, 0], "base:chest").unwrap();
    let (low, top) = (b.at(-2, 0, 0), b.at(-2, 2, 0));
    b.hold("copper_ore", 5).unwrap();
    let put = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: b.inv.selected as u16,
        slot2: 0,
        button: 0,
        count: 5,
    };
    b.slots(Window::Container([top.x, top.y, top.z]), &[put])
        .unwrap();
    b.until("矿进箱", |b| b.count("copper_ore") == 0).unwrap();
    b.set([-2, 1, 0], "base:hopper_floor").unwrap();
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    for at in [low, top] {
        b.until("区块", |b| b.game.block(at).is_some()).unwrap();
    }
    b.beats_until("搬到下面的箱子", 400, |b| ore_in(b, low) == 5)
        .unwrap();
    assert_eq!(ore_in(&mut b, top), 0);
}
