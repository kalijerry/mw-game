//! 装着东西的箱子拆掉、原地换成熔炉，马上存盘：箱里的东西恰好一份，熔炉里的照常保留。
use super::{view, world, World};
use mw_mod_containers::Containers;
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

const AT: [i32; 3] = [-2, 0, 0];

/// 背包里和地上的石头合计。
fn stones(b: &Stepper) -> u32 {
    let id = b.items.id("stone").unwrap();
    let drops = b.game.loose_items().filter(|d| d.item == id.0);
    b.count("stone") + drops.map(|d| d.count).sum::<u32>()
}

fn contents(b: &mut Stepper, pos: BlockPos) -> Vec<(String, u32)> {
    let data = b.chest(pos).unwrap().expect("那里是容器");
    let all = Containers::decode(&data, b.items.clone()).unwrap();
    let slots = all.get([pos.x, pos.y, pos.z]).unwrap().keyed();
    slots
        .into_iter()
        .flatten()
        .map(|(k, n)| (k.item.to_string(), n))
        .collect()
}

fn op(region: Region, kind: u8, slot: u16, count: u32) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot,
        slot2: 0,
        button: 0,
        count,
    }
}

#[test]
fn saving_right_after_replacing_a_chest_keeps_one_copy_of_everything() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(7);
    b.set(AT, "base:chest").unwrap();
    b.beats(3).unwrap();
    let at = b.at(AT[0], AT[1], AT[2]);
    b.hold("stone", 3).unwrap();
    let put = op(Region::Player, KIND_QUICK, b.inv.selected as u16, 3);
    b.slots(Window::Container([at.x, at.y, at.z]), &[put])
        .unwrap();
    b.until("石头进箱", |b| b.count("stone") == 0).unwrap();

    b.aim([-1.5, 0.4, 0.5]);
    b.dig(AT).unwrap();
    b.set(AT, "base:furnace").unwrap();
    b.hold("copper_ore", 1).unwrap();
    let clicks = [
        op(Region::Player, KIND_CLICK, b.inv.selected as u16, 0),
        op(Region::Machine, KIND_CLICK, 0, 0),
    ];
    b.slots(Window::Furnace([at.x, at.y, at.z]), &clicks)
        .unwrap();
    b.until("矿进熔炉", |b| b.count("copper_ore") == 0).unwrap();
    b.until("箱里的石头出来了", |b| stones(b) == 3).unwrap();

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("区块", |b| b.game.block(at).is_some()).unwrap();
    assert_eq!(b.game.block(at), Some(b.block_id("base:furnace")));
    b.until("石头还在", |b| stones(b) == 3).unwrap();
    assert_eq!(contents(&mut b, at), [("copper_ore".to_string(), 1)]);
    assert_eq!(stones(&b), 3);
}
