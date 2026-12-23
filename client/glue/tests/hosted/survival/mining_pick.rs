//! 联机中键选取：对准方块、掉落物与流体，选中状态经服务端往返后保持。
use crate::{creative, look_down, world};
use mw_net_glue::{Stepper, Window};
use mw_play::{FrameOutput, Mode, Survival};
use mw_player::{FrameInput, Hit};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, Coord};

/// 同 `Stepper::frame`，但把这一帧的结果交回来（镜头与准星目标）。
pub(super) fn frame_out(b: &mut Stepper) -> FrameOutput {
    b.net.receive(&mut b.game, &b.items, &mut b.inv);
    let mut s = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let out = b.game.frame_with(&FrameInput::default(), 0.05, &mut s);
    b.net.send(&mut b.game, 0.05);
    std::thread::sleep(std::time::Duration::from_millis(2));
    out
}

/// 本帧的（准星目标，眼睛，视线）。
fn sight(b: &mut Stepper) -> (Option<Hit>, [f64; 3], [f32; 3]) {
    let out = frame_out(b);
    let eye = out.camera.eye.to_array();
    (out.target, eye, b.game.player().look.direction().to_array())
}

/// 中键一次，并等服务端认账。
fn middle_click(
    b: &mut Stepper,
    (hit, eye, dir): (Option<Hit>, [f64; 3], [f32; 3]),
) -> Option<String> {
    let mut s = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let note = b.game.pick_look(&mut s, hit, eye, dir);
    b.frame(FrameInput::default());
    b.settle().unwrap();
    b.beats(3).unwrap();
    note
}

#[test]
fn the_middle_click_target_is_the_block_in_front_and_a_nearer_drop_wins() {
    let mut w = world(2026);
    let b = &mut w.bench;
    // 两格外挖出一个泥土掉落，在自动拾取半径外。
    b.set([2, 0, 0], "base:dirt").unwrap();
    b.aim([2.05, 0.5, 0.5]);
    b.dig([2, 0, 0]).unwrap();
    b.beats_until("掉落出现", 40, |b| b.game.loose_items().count() == 1)
        .unwrap();
    b.beats(20).unwrap();
    let pos = b.game.loose_items().next().unwrap().pos;
    let o = b.at(0, 0, 0);
    b.aim([
        (pos[0] - o.x as f64) as f32,
        (pos[1] - o.y as f64) as f32,
        (pos[2] - o.z as f64) as f32,
    ]);
    // 目标地面前有一个更近的掉落物：取掉落物的物品。
    let (hit, eye, dir) = sight(b);
    assert!(hit.is_some(), "掉落物后面是地面");
    let dirt = b.items.id("dirt").unwrap();
    assert_eq!(b.game.pick_target(hit, eye, dir), Some(dirt));
    // 看向天空：没有目标，不选取。
    assert_eq!(b.game.pick_target(None, eye, [0.0, 1.0, 0.0]), None);

    creative(b);
    look_down(b);
    let seen = sight(b);
    assert!(seen.0.is_some(), "低头看脚下有目标方块");
    let block_item = b
        .game
        .pick_target(seen.0, seen.1, seen.2)
        .expect("脚下的方块有对应物品");
    assert_eq!(middle_click(b, seen), None);
    b.until("手里是它", |b| {
        b.inv.held().is_some_and(|s| s.item == block_item)
    })
    .unwrap();
}

#[test]
fn middle_click_on_water_or_lava_picks_the_matching_bucket() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    look_down(b);
    let (_, eye, dir) = sight(b);
    let p = glam::DVec3::from_array(eye) + glam::Vec3::from_array(dir).as_dvec3() * 1.2;
    let [x, y, z] = p.to_array().map(|v| v.floor() as Coord);
    let spot = BlockPos::new(x, y, z);
    for (block, bucket) in [("base:water", "bucket_water"), ("base:lava", "bucket_lava")] {
        let id = b.block_id(block);
        let line = format!("/setblock {} {} {} {block}", spot.x, spot.y, spot.z);
        b.command(line, |b| b.game.block(spot) == Some(id)).unwrap();
        let (hit, eye, dir) = sight(b);
        let want = b.items.id(bucket).unwrap();
        assert_eq!(b.game.pick_target(hit, eye, dir), Some(want), "{block}");
    }
    // 创造模式中键取到桶放进手里。
    let seen = sight(b);
    assert_eq!(middle_click(b, seen), None);
    let lava = b.items.id("bucket_lava").unwrap();
    b.until("手里是熔岩桶", |b| {
        b.inv.held().is_some_and(|s| s.item == lava)
    })
    .unwrap();
}

#[test]
fn middle_click_with_the_eyes_in_fluid_picks_the_aimed_block() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    look_down(b);
    let seen = sight(b);
    assert!(seen.0.is_some(), "低头看脚下有目标方块");
    let want = b
        .game
        .pick_target(seen.0, seen.1, seen.2)
        .expect("脚下的方块有对应物品");
    for block in ["base:water", "base:lava"] {
        let (_, eye, _) = sight(b);
        let [x, y, z] = eye.map(|v| v.floor() as Coord);
        let spot = BlockPos::new(x, y, z);
        let id = b.block_id(block);
        let line = format!("/setblock {x} {y} {z} {block}");
        b.command(line, |b| b.game.block(spot) == Some(id)).unwrap();
        let (hit, eye, dir) = sight(b);
        assert_eq!(
            eye.map(|v| v.floor() as Coord),
            [x, y, z],
            "眼睛在{block}里"
        );
        assert!(hit.is_some(), "{block}里照样瞄得到方块");
        assert_eq!(b.game.pick_target(hit, eye, dir), Some(want), "{block}");
    }
}

#[test]
fn picked_existing_hotbar_slot_persists_across_subsequent_frames() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("stone", 9).unwrap();
    let click = |slot| SlotOp {
        region: Region::Player,
        kind: KIND_CLICK,
        slot,
        slot2: 0,
        button: 0,
        count: 0,
    };
    // 物品放在第 5 格（索引 4），当前选中第 1 格（索引 0）。
    b.slots(Window::Inventory, &[click(0), click(4)]).unwrap();
    let stone = b.items.id("stone").unwrap();
    b.until("挪到第五格", |b| {
        b.inv.inv.get(4).is_some_and(|s| s.item == stone)
    })
    .unwrap();
    b.frame(FrameInput {
        slot_key: Some(0),
        ..Default::default()
    });
    b.settle().unwrap();
    look_down(b);
    let seen = sight(b);
    assert_eq!(b.game.pick_target(seen.0, seen.1, seen.2), Some(stone));
    assert_eq!(b.mode, Mode::Survival);
    assert_eq!(middle_click(b, seen), None);
    for _ in 0..3 {
        b.beats(1).unwrap();
        assert_eq!((b.inv.selected, b.game.player().hotbar.selected()), (4, 4));
    }
}

#[test]
fn creative_pick_into_empty_slot_persists_across_subsequent_frames() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([0, -1, 0], "base:dirt").unwrap();
    creative(b);
    b.hold("stone", 1).unwrap();
    let stone = b.items.id("stone").unwrap();
    look_down(b);
    let seen = sight(b);
    let want = b
        .game
        .pick_target(seen.0, seen.1, seen.2)
        .expect("脚下有方块");
    assert_ne!(want, stone, "避免命中已占用的第 1 格");
    assert_eq!(middle_click(b, seen), None);
    b.until("进了第二格", |b| {
        b.inv.inv.get(1).is_some_and(|s| s.item == want)
    })
    .unwrap();
    for _ in 0..3 {
        b.beats(1).unwrap();
        assert_eq!((b.inv.selected, b.game.player().hotbar.selected()), (1, 1));
        assert_eq!(b.inv.inv.get(1).unwrap().item, want);
    }
}

#[test]
fn survival_pick_missing_returns_missing_notice() {
    let mut w = world(2026);
    let b = &mut w.bench;
    look_down(b);
    let seen = sight(b);
    assert!(middle_click(b, seen).is_some());
}
