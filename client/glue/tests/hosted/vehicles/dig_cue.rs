//! 挖载具上的箱子：挖得动有一声破坏声；背包装不下里面的东西时挖不动，也没有声音。
use super::carry::{corner, plain};
use super::kits::put_down;
use crate::World;
use mw_net_glue::{Stepper, Window};
use mw_play::SpaceBlockAction;
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

fn breaks(b: &Stepper) -> usize {
    let cues = b.cues.iter();
    cues.filter(|c| c.action == SpaceBlockAction::Break).count()
}

/// 场上唯一那辆车的 `cell` 上是不是箱子。
fn chest_at(b: &Stepper, cell: BlockPos) -> bool {
    let key = b.game.vehicles()[0];
    b.game.space_block(key, cell) == Some(b.block_id("base:chest"))
}

/// 按住左键挖准星那一格 `cell`，画面上没了就松手，再等服务端回话、画面落定。
fn dig(b: &mut Stepper, cell: BlockPos) {
    b.cues.clear();
    let hold = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    let gone = (0..400).any(|_| {
        b.frame(hold);
        !chest_at(b, cell)
    });
    assert!(gone, "一直没挖动");
    b.settle().unwrap();
    b.beats(20).unwrap();
}

/// 站在车上，对着 `aim` 那块车板放一只箱子，再对准它。返回箱子在车上的格子。
fn put_chest(b: &mut Stepper, aim: [f32; 3]) -> BlockPos {
    b.hold("chest", 1).unwrap();
    b.aim(aim);
    let [x, y, z] = b.game.space_aim().expect("准星在车板上").cell;
    b.click().unwrap();
    b.beats(10).unwrap();
    let cell = BlockPos::new(x, y + 1, z);
    assert!(chest_at(b, cell), "没放在 {cell:?}");
    b.aim(aim);
    assert_eq!(b.game.space_aim().map(|a| a.cell), Some([x, y + 1, z]));
    cell
}

#[test]
fn a_stocked_chest_stays_silent_when_the_bag_is_full() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    put_down(&mut b, "vehicle_kit_truck", [0.5, 1.0, -2.5]);
    let key = b.game.vehicles()[0].0;
    let [x, y, z] = b.game.deck_point(key, [1.5, 0.05, 0.5]).unwrap().to_array();
    b.command(format!("/tp {x} {y} {z}"), |b| b.game.on_space().is_some())
        .unwrap();
    b.beats(10).unwrap();
    let floor = b.game.deck_point(key, [1.5, 0.0, -0.5]).unwrap().as_vec3();
    let aim = (floor - corner(&b)).to_array();

    // 空箱子挖得动，响一声。
    let cell = put_chest(&mut b, aim);
    dig(&mut b, cell);
    assert!(!chest_at(&b, cell), "空箱子应挖掉");
    assert_eq!(breaks(&b), 1);

    // 箱子里装一样东西，背包塞满：挖不动。
    let cell = put_chest(&mut b, aim);
    b.hold("dirt", 1).unwrap();
    b.aim(aim);
    b.click().unwrap();
    let at = b.opened.expect("箱子窗口");
    let op = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: b.inv.selected as u16,
        slot2: 0,
        button: 0,
        count: 1,
    };
    b.slots(Window::Container([at.x, at.y, at.z]), &[op])
        .unwrap();
    b.until("装进箱子", |b| b.count("dirt") == 0).unwrap();
    while b.inv.inv.slots().iter().any(Option::is_none) {
        let had = b.count("stone");
        b.command("/give stone 64".into(), |b| b.count("stone") == had + 64)
            .unwrap();
    }
    b.aim(aim);
    dig(&mut b, cell);
    assert!(chest_at(&b, cell), "箱子应还在");
    assert_eq!(breaks(&b), 0, "没挖动却响了");
}
