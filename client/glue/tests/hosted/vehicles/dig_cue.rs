//! 挖载具上的方块的声音提示：位置跟着车；箱子里的东西背包装不下时挖不动，也没有声音。
use super::carry::{corner, plain};
use super::kits::put_down;
use crate::World;
use mw_net_glue::{Stepper, Window};
use mw_play::{Mode, SpaceBlockAction, SpaceBlockCue};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockId, BlockPos, AIR};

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

/// 场上唯一那辆车的 `cell` 上是不是石头。
fn stone_at(b: &Stepper, cell: BlockPos) -> bool {
    let key = b.game.vehicles()[0];
    b.game.space_block(key, cell) == Some(b.block_id("base:stone"))
}

/// 对着 `aim` 那块车板上放一块石头，返回它在车上的格子和此刻的中心。
fn put_stone(b: &mut Stepper, aim: [f32; 3]) -> (BlockPos, [f32; 3]) {
    b.hold("stone", 1).unwrap();
    b.aim(aim);
    let [x, y, z] = b.game.space_aim().expect("准星在车板上").cell;
    b.click().unwrap();
    b.beats(10).unwrap();
    let cell = BlockPos::new(x, y + 1, z);
    assert!(stone_at(b, cell), "没放在 {cell:?}");
    (cell, middle(b, [x, y + 1, z]))
}

/// 车上一格此刻的中心，相对出生点那一角。
fn middle(b: &Stepper, cell: [mw_world::Coord; 3]) -> [f32; 3] {
    let key = b.game.vehicles()[0].0;
    let at = cell.map(|v| v as f32 + 0.5);
    (b.game.deck_point(key, at).unwrap().as_vec3() - corner(b)).to_array()
}

/// 按着 `input` 直到 `cell` 空了，返回期间的提示。
fn knock(b: &mut Stepper, cell: BlockPos, input: FrameInput) -> Vec<SpaceBlockCue> {
    let key = b.game.vehicles()[0];
    b.cues.clear();
    let gone = (0..400).any(|_| {
        b.frame(input);
        b.game.space_block(key, cell).is_none_or(|x| x == AIR)
    });
    assert!(gone, "一直没挖动");
    b.cues.clone()
}

/// 破坏声只有一声，是 `block`，落在 `at` 那一格的中心。
fn one_break_at(b: &Stepper, cues: &[SpaceBlockCue], block: BlockId, at: [f32; 3]) {
    let broke: Vec<_> = cues
        .iter()
        .filter(|c| c.action == SpaceBlockAction::Break)
        .collect();
    assert_eq!(broke.len(), 1, "{cues:?}");
    assert_eq!(broke[0].block, block);
    let want = corner(b) + glam::Vec3::from_array(at);
    let got = glam::Vec3::from_array(broke[0].at.map(|v| v as f32));
    assert!(got.distance(want) < 0.1, "{got} {want}");
}

#[test]
fn digging_a_vehicle_sounds_where_the_block_is() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    put_down(&mut b, "vehicle_kit_truck", [0.5, 1.0, -2.5]);
    let key = b.game.vehicles()[0];
    let [x, y, z] = b
        .game
        .deck_point(key.0, [1.5, 0.05, 0.5])
        .unwrap()
        .to_array();
    b.command(format!("/tp {x} {y} {z}"), |b| b.game.on_space().is_some())
        .unwrap();
    b.beats(10).unwrap();
    let floor = b
        .game
        .deck_point(key.0, [1.5, 0.0, -0.5])
        .unwrap()
        .as_vec3();
    let aim = (floor - corner(&b)).to_array();
    let hold = FrameInput {
        attack_held: true,
        ..Default::default()
    };

    // 站在车上按住挖：先有挖掘声，最后一声破坏声。
    let (cell, at) = put_stone(&mut b, aim);
    b.aim(at);
    let cues = knock(&mut b, cell, hold);
    assert!(cues.iter().any(|c| c.action == SpaceBlockAction::Dig));
    one_break_at(&b, &cues, b.block_id("base:stone"), at);
    b.settle().unwrap();
    b.beats(20).unwrap();

    // 创造瞬破没有进度帧，也要响；再对空处按不响。
    b.mode = Mode::Creative;
    let n = b.net.replies.len();
    b.command("/gamemode creative".into(), |b| b.net.replies.len() > n)
        .unwrap();
    let (cell, at) = put_stone(&mut b, aim);
    b.aim(at);
    let instant = FrameInput {
        creative_break: true,
        ..hold
    };
    let cues = knock(&mut b, cell, instant);
    one_break_at(&b, &cues, b.block_id("base:stone"), at);
    b.settle().unwrap();
    b.beats(20).unwrap();
    b.aim([at[0] + 60.0, at[1] + 20.0, at[2]]);
    assert!(b.game.space_aim().is_none(), "应对着车外的空处");
    b.cues.clear();
    b.frame(instant);
    assert!(b.cues.iter().all(|c| c.action != SpaceBlockAction::Break));

    // 站在车外地上挖车帮，位置照样跟着车。
    let beside = b.game.deck_point(key.0, [5.0, 0.0, -0.5]).unwrap();
    let (x, z) = (beside.x, beside.z);
    let y = f64::from(corner(&b).y) + 1.0;
    b.command(format!("/tp {x} {y} {z}"), |b| b.game.on_space().is_none())
        .unwrap();
    b.beats(20).unwrap();
    b.aim(middle(&b, [2, -1, -1]));
    let [x, y, z] = b.game.space_aim().expect("准星在车帮上").cell;
    let cell = BlockPos::new(x, y, z);
    let block = b.game.space_block(key, cell).unwrap();
    let at = middle(&b, [x, y, z]);
    let cues = knock(&mut b, cell, instant);
    one_break_at(&b, &cues, block, at);
}
