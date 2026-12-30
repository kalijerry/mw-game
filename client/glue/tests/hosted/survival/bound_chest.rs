//! 绑定储物箱的手上操作：两只箱子打开的是同一份自己的东西，可点选可整叠搬。
use crate::{world, World};
use mw_net_glue::{Stepper, Window};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, BlockRegistry, AIR};

const FIRST: [i32; 3] = [-2, 0, 0];
const SECOND: [i32; 3] = [-2, 0, 2];

fn place(b: &mut Stepper, cell: [i32; 3], hotbar: usize, left: u32) -> BlockPos {
    let at = b.at(cell[0], cell[1], cell[2]);
    let block = b.game.registry().lookup("base:bound_chest").unwrap();
    b.frame(FrameInput {
        slot_key: Some(hotbar),
        ..Default::default()
    });
    b.settle().unwrap();
    let p = b.at(cell[0], -1, cell[2]);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let floor = [cell[0], -1, cell[2]];
    let mid = |i: usize| floor[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
    b.click().unwrap();
    b.until("放下绑定箱", |b| b.game.block(at) == Some(block))
        .unwrap();
    b.until("手里少一只", |b| b.count("bound_chest") == left)
        .unwrap();
    at
}

/// 换到空手右键，窗口应当指向这只箱子。
fn open(b: &mut Stepper, cell: [i32; 3], at: BlockPos) {
    b.frame(FrameInput {
        slot_key: Some(8),
        ..Default::default()
    });
    b.settle().unwrap();
    b.aim([
        cell[0] as f32 + 0.5,
        cell[1] as f32 + 0.5,
        cell[2] as f32 + 0.5,
    ]);
    b.opened = None;
    b.click().unwrap();
    assert_eq!(b.opened, Some(at), "右键应打开绑定箱");
}

fn act(b: &mut Stepper, at: BlockPos, region: Region, kind: u8, slot: usize, count: u32) {
    let op = SlotOp {
        region,
        kind,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count,
    };
    b.slots(Window::Container([at.x, at.y, at.z]), &[op])
        .unwrap();
}

fn stored(b: &mut Stepper, at: BlockPos) -> Vec<u32> {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("那里应打得开");
    b.game.install_remote_chest(at, &data).unwrap();
    let chest = b.game.chest_at(at).unwrap();
    let slots = chest.read().unwrap().slots().to_vec();
    slots.iter().flatten().map(|s| s.count).collect()
}

#[test]
fn both_bound_chests_show_the_same_personal_contents() {
    let World { bench: mut b, .. } = world(2026);
    b.hold("cobble", 5).unwrap();
    b.hold("bound_chest", 2).unwrap();
    let bar = |b: &Stepper, key: &str| {
        let id = b.items.id(key).unwrap();
        (0..9)
            .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
            .unwrap()
    };
    let held = bar(&b, "bound_chest");
    let first = place(&mut b, FIRST, held, 1);
    let second = place(&mut b, SECOND, held, 0);

    open(&mut b, FIRST, first);
    let from = bar(&b, "cobble");
    act(&mut b, first, Region::Player, KIND_QUICK, from, 5);
    b.until("圆石存进去", |b| b.count("cobble") == 0).unwrap();
    assert_eq!(stored(&mut b, second), vec![5], "另一只里是同一份");

    open(&mut b, SECOND, second);
    // 点起整叠再放到第三格。
    act(&mut b, second, Region::Machine, KIND_CLICK, 0, 1);
    act(&mut b, second, Region::Machine, KIND_CLICK, 2, 1);
    assert_eq!(stored(&mut b, first), vec![5]);
    act(&mut b, second, Region::Machine, KIND_QUICK, 2, 5);
    b.until("圆石取回背包", |b| b.count("cobble") == 5).unwrap();
    assert!(stored(&mut b, first).is_empty());

    b.aim([
        FIRST[0] as f32 + 0.5,
        FIRST[1] as f32 + 0.5,
        FIRST[2] as f32 + 0.5,
    ]);
    b.dig(FIRST).unwrap();
    b.until("挖掉第一只", |b| b.game.block(first) == Some(AIR))
        .unwrap();
}
