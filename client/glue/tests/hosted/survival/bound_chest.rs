//! 跨维个人绑定储物箱的手上操作：放下、右键打开、存入、普通挖毁不散落且新放一只仍能取出。
use crate::{world, World};
use mw_net_glue::{Stepper, Window};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, BlockRegistry, AIR};

const FLOOR: [i32; 3] = [-2, -1, 0];
const BOX: [i32; 3] = [-2, 0, 0];
const KEY: &str = "bound_chest";

fn place(b: &mut Stepper) -> BlockPos {
    let at = b.at(BOX[0], BOX[1], BOX[2]);
    let block = b.game.registry().lookup("base:bound_chest").unwrap();
    let p = b.at(FLOOR[0], FLOOR[1], FLOOR[2]);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let mid = |i: usize| FLOOR[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
    b.click().unwrap();
    b.until("放下个人绑定储物箱", |b| {
        b.game.block(at) == Some(block)
    })
    .unwrap();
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

fn open(b: &mut Stepper, at: BlockPos) {
    b.frame(FrameInput {
        slot_key: Some(1),
        ..Default::default()
    });
    b.settle().unwrap();
    b.aim([BOX[0] as f32 + 0.5, 0.5, BOX[2] as f32 + 0.5]);
    b.opened = None;
    b.click().unwrap();
    assert_eq!(b.opened, Some(at), "右键应打开个人绑定储物箱");
}

fn select_key(b: &mut Stepper, key: &str) {
    let id = b.items.id(key).unwrap();
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
        .expect("快捷栏里应有该物品");
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
}

#[test]
fn a_bound_chest_keeps_items_across_break_and_replace() {
    let World { bench: mut b, .. } = world(2027);
    b.hold("cobble", 5).unwrap();
    b.hold(KEY, 2).unwrap();
    select_key(&mut b, KEY);
    let at = place(&mut b);
    open(&mut b, at);

    let cobble = b.items.id("cobble").unwrap();
    let from = (0..b.inv.inv.len())
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == cobble))
        .expect("背包里有圆石");
    quick(&mut b, at, Region::Player, from);
    b.settle().unwrap();
    b.until("圆石存进绑定箱", |b| b.count("cobble") == 0)
        .unwrap();

    b.aim([BOX[0] as f32 + 0.5, 0.5, BOX[2] as f32 + 0.5]);
    b.dig(BOX).unwrap();
    b.until("绑定箱挖毁", |b| b.game.block(at) == Some(AIR))
        .unwrap();
    assert_eq!(b.count("cobble"), 0, "绑定箱内容跟着玩家走，不随方块散落");

    select_key(&mut b, KEY);
    let at = place(&mut b);
    open(&mut b, at);
    quick(&mut b, at, Region::Machine, 0);
    b.until("圆石从新放的绑定箱取回", |b| {
        b.count("cobble") == 5
    })
    .unwrap();
}
