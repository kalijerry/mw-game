//! 便携折叠储物箱的手上操作：放下、右键打开、存取、挖起后东西还在箱子里，取出后归还。
use crate::{world, World};
use mw_net_glue::{Stepper, Window};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, BlockRegistry, AIR};

const FLOOR: [i32; 3] = [-2, -1, 0];
const BOX: [i32; 3] = [-2, 0, 0];
const KEY: &str = "portable_box_red";

/// 对着地面右键放下手里的箱子。
fn place(b: &mut Stepper) -> BlockPos {
    let at = b.at(BOX[0], BOX[1], BOX[2]);
    let block = b.game.registry().lookup("base:portable_box_red").unwrap();
    let p = b.at(FLOOR[0], FLOOR[1], FLOOR[2]);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let mid = |i: usize| FLOOR[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
    b.click().unwrap();
    b.until("放下便携箱", |b| b.game.block(at) == Some(block))
        .unwrap();
    b.until("手里的箱子扣掉", |b| b.count(KEY) == 0).unwrap();
    at
}

fn quick(b: &mut Stepper, at: BlockPos, region: Region, slot: usize) {
    let op = SlotOp {
        region,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 5,
    };
    b.slots(Window::Container([at.x, at.y, at.z]), &[op])
        .unwrap();
}

/// 换到空手，对着箱子右键，窗口应当指向它。
fn open(b: &mut Stepper, at: BlockPos) {
    b.frame(FrameInput {
        slot_key: Some(1),
        ..Default::default()
    });
    b.settle().unwrap();
    b.aim([BOX[0] as f32 + 0.5, 0.5, BOX[2] as f32 + 0.5]);
    b.opened = None;
    b.click().unwrap();
    assert_eq!(b.opened, Some(at), "右键应打开便携箱");
}

fn break_box(b: &mut Stepper, at: BlockPos) {
    b.aim([BOX[0] as f32 + 0.5, 0.5, BOX[2] as f32 + 0.5]);
    b.dig(BOX).unwrap();
    b.until("箱子挖起", |b| b.game.block(at) == Some(AIR))
        .unwrap();
    b.until("箱子回到背包", |b| b.count(KEY) == 1).unwrap();
}

#[test]
fn a_portable_box_keeps_what_was_put_in_it() {
    let World { bench: mut b, .. } = world(2026);
    b.hold("cobble", 5).unwrap();
    b.hold(KEY, 1).unwrap();
    let at = place(&mut b);
    open(&mut b, at);

    let cobble = b.items.id("cobble").unwrap();
    let from = (0..b.inv.inv.len())
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == cobble))
        .expect("背包里有圆石");
    quick(&mut b, at, Region::Player, from);
    b.settle().unwrap();
    b.until("圆石存进箱子", |b| b.count("cobble") == 0).unwrap();

    break_box(&mut b, at);
    assert_eq!(b.count("cobble"), 0, "东西跟着箱子走，不散落");

    let boxed = b.items.id(KEY).unwrap();
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == boxed))
        .expect("挖起的箱子在快捷栏");
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
    let at = place(&mut b);
    open(&mut b, at);
    quick(&mut b, at, Region::Machine, 0);
    b.until("圆石取回背包", |b| b.count("cobble") == 5).unwrap();
}
