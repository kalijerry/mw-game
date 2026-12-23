//! 盔甲铭刻的移动效果在进程内服务里生效（#3715）。期望值按铭刻说明独立推算。
use crate::{world, World};
use mw_net_glue::{Stepper, Window};
use mw_player::{FrameInput, MoveInput};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;

/// 要一件带 `ench` 的铁护甲并穿上。
fn wear(b: &mut Stepper, part: &str, ench: &str) {
    let key = format!("iron_{part}");
    b.command(format!("/give {key} 1 {ench}"), |b| b.count(&key) >= 1)
        .unwrap();
    let item = b.items.id(&key).unwrap();
    let slot = (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .unwrap();
    let op = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 1,
    };
    b.slots(Window::Inventory, &[op]).unwrap();
    b.until("穿上护甲", |b| b.count(&key) == 0).unwrap();
    b.beats(5).unwrap();
}

/// 往前走 30 帧走出的水平距离，停稳后再量。
fn stride(b: &mut Stepper) -> f64 {
    b.aim([8.5, 1.6, 0.5]);
    let from = b.game.player().body.pos;
    // 每走一帧让服务端跟一拍，不然会按超速拉回。
    for _ in 0..30 {
        b.walk(1);
        b.beats(1).unwrap();
    }
    b.beats(20).unwrap();
    let to = b.game.player().body.pos;
    (to.x - from.x).hypot(to.z - from.z)
}

/// 原地跳一次离地的最大高度。
fn hop(b: &mut Stepper) -> f64 {
    let floor = b.game.player().body.pos.y;
    let mut top = floor;
    for i in 0..30 {
        b.frame(FrameInput {
            movement: MoveInput {
                jump: i < 3,
                ..Default::default()
            },
            ..Default::default()
        });
        top = top.max(b.game.player().body.pos.y);
    }
    top - floor
}

#[test]
fn gale_step_walks_faster_and_is_not_pulled_back() {
    let plain = stride(&mut world(2026).bench);
    let mut w = world(2026);
    wear(&mut w.bench, "boots", "gale_step:2");
    let fast = stride(&mut w.bench);
    // 二级疾步快二成四。
    assert!(fast > plain * 1.1, "穿前 {plain}，穿后 {fast}");
}

#[test]
fn heavy_curse_shortens_the_jump() {
    let plain = hop(&mut world(2026).bench);
    let mut w = world(2026);
    wear(&mut w.bench, "leggings", "curse_heavy:1");
    let low = hop(&mut w.bench);
    assert!(low < plain * 0.9, "穿前 {plain}，穿后 {low}");
}

/// 脚下那层东边一格换成 `fluid`。
fn pool(w: &mut World, fluid: &str) {
    w.bench.set([1, -1, 0], fluid).unwrap();
}

#[test]
fn frost_stride_freezes_water_underfoot_and_thaws_later() {
    let mut w = world(2026);
    wear(&mut w.bench, "boots", "frost_stride:1");
    pool(&mut w, "base:water");
    let b = &mut w.bench;
    let (at, ice) = (b.at(1, -1, 0), b.block_id("base:ice"));
    b.beats_until("结冰", 60, |b| b.game.block(at) == Some(ice))
        .unwrap();
    // 脱开水边，六秒后化回水。
    let water = b.block_id("base:water");
    b.command("/clear".into(), |b| b.count("iron_boots") == 0)
        .unwrap();
    b.beats_until("化冻", 200, |b| b.game.block(at) == Some(water))
        .unwrap();
}

#[test]
fn magma_walk_crusts_lava_underfoot() {
    let mut w = world(2026);
    wear(&mut w.bench, "boots", "magma_walk:1");
    pool(&mut w, "base:lava");
    let b = &mut w.bench;
    let (at, crust) = (b.at(1, -1, 0), b.block_id("base:stone"));
    b.beats_until("结壳", 60, |b| b.game.block(at) == Some(crust))
        .unwrap();
}

#[test]
fn aqua_breath_holds_more_air() {
    let mut w = world(2026);
    let plain = w.bench.game.vitals_view().max_air_ms;
    wear(&mut w.bench, "helmet", "aqua_breath:2");
    let b = &mut w.bench;
    // 每级多五成。
    b.beats_until("闭气变长", 40, |b| {
        b.game.vitals_view().max_air_ms == plain * 2
    })
    .unwrap();
}

#[test]
fn thawing_leaves_blocks_placed_over_the_ice_alone() {
    let mut w = world(2026);
    wear(&mut w.bench, "boots", "frost_stride:1");
    pool(&mut w, "base:water");
    let b = &mut w.bench;
    let (at, ice) = (b.at(1, -1, 0), b.block_id("base:ice"));
    b.beats_until("结冰", 60, |b| b.game.block(at) == Some(ice))
        .unwrap();
    b.set([1, -1, 0], "base:stone").unwrap();
    b.beats(200).unwrap();
    assert_eq!(b.game.block(at), Some(b.block_id("base:stone")));
}
