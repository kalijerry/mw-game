//! 饥饿与进食：饱食度和饱和度都满才吃不下，长按吃满才扣一件，进食减速，低饱腹不能疾跑。
use crate::world;
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use std::time::{Duration, Instant};

/// 不推进世界，多走一会儿帧，让轮询来的体征和背包到手。
pub(super) fn catch_up(b: &mut Stepper) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1200) {
        b.frame(FrameInput::default());
    }
}

/// 脚和头两格都填上石头。只填头那格的话，人会自己趴下躲开，闷不着。
pub(super) fn bury(b: &mut Stepper) {
    b.set([0, 1, 0], "base:stone").unwrap();
    b.set([0, 0, 0], "base:stone").unwrap();
}

/// 把 [`bury`] 填的两格清掉。
pub(super) fn dig_out(b: &mut Stepper) {
    b.set([0, 0, 0], "base:air").unwrap();
    b.set([0, 1, 0], "base:air").unwrap();
}

/// 埋进石头掉血，再回血把饱腹耗掉一截，最后补满生命。人须站在出生点。
pub(super) fn make_hungry(b: &mut Stepper) {
    bury(b);
    b.beats(100).unwrap();
    dig_out(b);
    b.beats(300).unwrap();
    b.until("回血耗掉饱腹", |b| {
        b.game.hunger_view().bar < b.game.hunger_view().max
    })
    .unwrap();
    b.command("/heal".into(), |b| {
        b.game.vitals_view().health == b.game.vitals_view().max_health
    })
    .unwrap();
    catch_up(b);
}

/// 按住右键 `frames` 帧。
fn hold_use(b: &mut Stepper, frames: usize) {
    for _ in 0..frames {
        b.frame(FrameInput {
            use_held: true,
            ..Default::default()
        });
    }
}

#[test]
fn berries_are_eaten_after_a_full_hold_and_not_when_full() {
    let mut w = world(2026);
    let b = &mut w.bench;
    make_hungry(b);
    b.hold("berry", 16).unwrap();
    // 看天，右键不会点到任何方块。
    b.aim([0.5, 12.0, -3.0]);
    let berry = b.items.id("berry").unwrap();
    let food = b.items.get(berry).food.as_ref().unwrap();
    // 台架一帧 50 毫秒。
    let full_hold = food.eat_duration_ms().div_ceil(50) as usize;
    let before = b.game.hunger_view().bar;

    hold_use(b, full_hold * 5 / 8);
    assert!(b.game.hunger_view().eating > 0.4, "吃到一半有进度");
    b.settle().unwrap();
    assert_eq!(b.count("berry"), 16, "没吃完不扣");
    hold_use(b, full_hold * 5 / 8);
    b.frame(FrameInput::default());
    b.until("吃完扣一件", |b| b.count("berry") == 15).unwrap();
    b.until("饱腹增加", |b| b.game.hunger_view().bar > before)
        .unwrap();

    // 饱食满了还要接着吃，直到饱和度也满。
    let stuffed = |b: &Stepper| {
        let h = b.game.hunger_view();
        h.bar == h.max && h.saturation == u32::from(h.max) * 1_000
    };
    let mut ate_on_full_bar = false;
    for _ in 0..15 {
        if stuffed(b) {
            break;
        }
        let full_bar = b.game.hunger_view().bar == b.game.hunger_view().max;
        let count = b.count("berry");
        // 两餐之间要隔一段游戏时间。
        b.beats(40).unwrap();
        hold_use(b, full_hold);
        b.frame(FrameInput::default());
        b.settle().unwrap();
        catch_up(b);
        ate_on_full_bar |= full_bar && b.count("berry") < count;
    }
    assert!(ate_on_full_bar, "饱食满、饱和未满时照常能吃");
    assert!(stuffed(b), "{:?}", b.game.hunger_view());
    let left = b.count("berry");
    b.beats(40).unwrap();
    hold_use(b, full_hold * 2);
    b.frame(FrameInput::default());
    b.settle().unwrap();
    catch_up(b);
    assert_eq!(b.count("berry"), left, "两项都满不再吃");
}

#[test]
fn eating_slows_movement_and_restores_when_released() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("berry", 3).unwrap();
    b.aim([0.5, 12.0, -3.0]);
    hold_use(b, 2);
    assert!(b.game.hunger_view().eating > 0.0);
    let scale = b.game.player().cfg.gear_scale;
    assert!((scale - 0.35).abs() < 1e-4, "进食中速度倍率 {scale}");
    b.frame(FrameInput::default());
    b.frame(FrameInput::default());
    assert_eq!(b.game.hunger_view().eating, 0.0);
    assert!((b.game.player().cfg.gear_scale - 1.0).abs() < 1e-4);
}

#[test]
fn switching_to_creative_fills_the_hunger_bar() {
    let mut w = world(2026);
    let b = &mut w.bench;
    make_hungry(b);
    assert!(b.game.hunger_view().bar < b.game.hunger_view().max);
    crate::creative(b);
    catch_up(b);
    // 切回生存再看：服务端记着的也是满的。
    b.command("/gamemode survival".into(), |_| true).unwrap();
    b.mode = mw_play::Mode::Survival;
    b.beats(5).unwrap();
    catch_up(b);
    assert_eq!(b.game.hunger_view().bar, b.game.hunger_view().max);
}
