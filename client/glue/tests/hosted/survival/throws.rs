//! 丢出：手持格或光标上的堆搬到地面，背包与地面合计不变。
use crate::{world, World};
use mw_net_glue::{window_cmd, Stepper, Window};
use mw_play::{Action, FROM_CURSOR};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;

const DIRT: &str = "dirt";

/// 手里拿着 `count` 个泥土。返回快捷栏格号。
fn holding(count: u32) -> (World, u8) {
    let mut w = world(2026);
    w.bench.hold(DIRT, count).unwrap();
    let slot = w.bench.inv.selected as u8;
    (w, slot)
}

/// 发一次丢出，返回服务端认不认。
pub(crate) fn throw(b: &mut Stepper, from: u8, count: u32) -> Result<(), String> {
    let aim = b.game.throw_aim();
    let cmd = window_cmd(Action::Throw { from, count, aim }, aim).unwrap();
    let key = b.net.command(cmd).unwrap();
    b.settle().unwrap();
    b.net.outcomes.remove(&key).expect("有结论")
}

fn on_the_ground(b: &Stepper) -> u32 {
    let id = b.items.id(DIRT).unwrap();
    let drops = b.game.loose_items().filter(|d| d.item == id.0);
    drops.map(|d| d.count).sum()
}

#[test]
fn throwing_from_the_held_slot_moves_items_to_the_ground() {
    let (mut w, slot) = holding(10);
    let b = &mut w.bench;
    throw(b, slot, 3).unwrap();
    b.until("背包与地面", |b| {
        (b.count(DIRT), on_the_ground(b)) == (7, 3)
    })
    .unwrap();
}

#[test]
fn throwing_the_cursor_stack_leaves_the_rest_on_the_cursor() {
    let (mut w, slot) = holding(6);
    let b = &mut w.bench;
    let pick_up = SlotOp {
        region: Region::Player,
        kind: KIND_CLICK,
        slot: slot.into(),
        slot2: 0,
        button: 0,
        count: 0,
    };
    b.slots(Window::Inventory, &[pick_up]).unwrap();
    let held = |b: &Stepper| b.inv.cursor.0.map_or(0, |s| s.count);
    b.until("拿起整堆", |b| held(b) == 6).unwrap();
    throw(b, FROM_CURSOR, 2).unwrap();
    b.until("光标与地面", |b| (held(b), on_the_ground(b)) == (4, 2))
        .unwrap();
}

#[test]
fn a_bad_throw_changes_nothing() {
    let (mut w, slot) = holding(2);
    let b = &mut w.bench;
    assert!(throw(b, slot, 5).is_err());
    b.sync(crate::feet(b)).unwrap();
    assert_eq!((b.count(DIRT), on_the_ground(b)), (2, 0));
}
