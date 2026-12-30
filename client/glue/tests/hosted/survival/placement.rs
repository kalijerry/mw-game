//! 经本地服务核对右键放置的预测与权威结果。

use crate::{feet, world};
use mw_net_glue::Stepper;
use mw_play::{Mode, RemoteCmd, Survival};
use mw_player::FrameInput;
use mw_ui::slot_ops::PALETTE_GIVE;
use mw_world::{BlockPos, AIR};

fn place() -> FrameInput {
    FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    }
}

fn enter_creative(b: &mut Stepper) {
    let before = b.net.replies.len();
    b.command("/gamemode creative".into(), |b| {
        b.net.replies.len() > before
    })
    .unwrap();
    assert!(b.net.replies[before].0, "{:?}", b.net.replies[before]);
    b.mode = Mode::Creative;
}

fn take_from_palette(b: &mut Stepper, key: &str) {
    let item = b.items.id(key).unwrap();
    let take = b
        .net
        .command(RemoteCmd::Palette {
            item: item.0,
            button: PALETTE_GIVE,
        })
        .unwrap();
    b.until("创造物品栏取物到手", |b| {
        b.inv.held().is_some_and(|s| s.item == item)
    })
    .unwrap();
    assert_eq!(b.net.outcomes.remove(&take), Some(Ok(())));
}

fn server_block(b: &Stepper, at: BlockPos) -> String {
    b.net
        .stage(move |scene| scene.block([at.x, at.y, at.z]).unwrap())
        .unwrap()
        .unwrap()
}

#[test]
fn water_plant_from_palette_stays_unplaced_on_dry_ground() {
    let mut w = world(7);
    let b = &mut w.bench;
    enter_creative(b);
    let at = b.at(0, 0, -2);
    let support = b.at(0, -1, -2);
    b.aim([0.5, 0.0, -1.5]);
    take_from_palette(b, "sea_grass");
    b.net.outcomes.clear();

    let dry = b.frame_out(place());
    assert_eq!(
        dry.target.unwrap().cell.to_array(),
        [support.x, support.y, support.z]
    );
    b.settle().unwrap();
    assert_eq!(
        dry.placed, None,
        "干地上不能先画出水草：{:?}",
        b.net.outcomes
    );
    assert!(b.net.outcomes.is_empty(), "{:?}", b.net.outcomes);
    assert_eq!(server_block(b, at), "base:air");
    assert_eq!(b.game.block(at), Some(AIR));

    b.set([0, 0, -2], "base:water").unwrap();
    let grass = b.block_id("base:sea_grass");
    assert_eq!(b.frame_out(place()).placed, Some(at));
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.len(), 1, "{:?}", b.net.outcomes);
    assert!(
        b.net.outcomes.values().all(Result::is_ok),
        "{:?}",
        b.net.outcomes
    );
    assert_eq!(server_block(b, at), "base:sea_grass");
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(grass));
}

#[test]
fn two_quick_clicks_while_flying_place_both_blocks() {
    let mut w = world(7);
    let b = &mut w.bench;
    enter_creative(b);
    take_from_palette(b, "stone");

    let origin = b.at(0, 0, 0);
    let base = feet(b);
    b.net.enable_virtual_clock();
    b.beats(1).unwrap();
    b.game.allow_flight(true);
    assert!(b.game.set_flying(true));
    for _ in 0..8 {
        let mut climb = FrameInput::default();
        climb.movement.jump = true;
        b.frame(climb);
        b.net.tick().unwrap();
    }
    b.beats(5).unwrap();
    assert!(b.game.flying());
    assert!(b.game.player().body.pos.y > base.y as f64 + 2.0);
    b.aim([
        (base.x - origin.x) as f32 + 0.5,
        0.0,
        (base.z - origin.z) as f32 + 0.5,
    ]);
    b.net.outcomes.clear();

    let cells = [base, base.offset([0, 1, 0])];
    let stone = b.block_id("base:stone");
    // 先交两帧的输入，再收回执。第二次点击用到第一次显示的方块。
    for at in cells {
        let mut hand = Survival {
            inv: &mut b.inv,
            items: &b.items,
            mode: b.mode,
        };
        let out = b.game.frame_with(&place(), 0.05, &mut hand);
        assert_eq!(out.placed, Some(at));
        assert_eq!(b.game.block(at), Some(stone));
        b.net.send(&mut b.game, 0.05);
    }
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.len(), 2, "{:?}", b.net.outcomes);
    assert!(
        b.net.outcomes.values().all(Result::is_ok),
        "{:?}",
        b.net.outcomes
    );
    for at in cells {
        assert_eq!(server_block(b, at), "base:stone");
        b.sync(at).unwrap();
        assert_eq!(b.game.block(at), Some(stone));
    }
}
