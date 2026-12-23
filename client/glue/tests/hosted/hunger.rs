//! 饥饿与进食：饿了才吃得下，长按吃满才扣一件，进食减速，低饱腹不能疾跑。
use super::{creative, world};
use mw_net_glue::Stepper;
use mw_play::Survival;
use mw_player::{FrameInput, MoveInput};
use std::time::{Duration, Instant};

/// 不推进世界，多走一会儿帧，让轮询来的体征和背包到手。
pub(super) fn catch_up(b: &mut Stepper) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1200) {
        b.frame(FrameInput::default());
    }
}

/// 头埋进石头掉血，再回血把饱腹耗掉一截，最后补满生命。人须站在出生点。
pub(super) fn make_hungry(b: &mut Stepper) {
    b.set([0, 1, 0], "base:stone").unwrap();
    b.beats(100).unwrap();
    b.set([0, 1, 0], "base:air").unwrap();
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

    for _ in 0..12 {
        if b.game.hunger_view().bar == b.game.hunger_view().max {
            break;
        }
        // 两餐之间要隔一段游戏时间。
        b.beats(40).unwrap();
        hold_use(b, full_hold);
        b.frame(FrameInput::default());
        b.settle().unwrap();
        catch_up(b);
    }
    assert_eq!(b.game.hunger_view().bar, b.game.hunger_view().max);
    let left = b.count("berry");
    b.beats(40).unwrap();
    hold_use(b, full_hold * 2);
    b.frame(FrameInput::default());
    b.settle().unwrap();
    catch_up(b);
    assert_eq!(b.count("berry"), left, "吃饱了不再吃");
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

/// 按一下疾跑并往前走一帧，返回这一帧的提示。
fn sprint(b: &mut Stepper) -> Vec<String> {
    let input = FrameInput {
        sprint_pressed: true,
        movement: MoveInput {
            forward: 1.0,
            sprint: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut survival = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    b.game.frame_with(&input, 0.05, &mut survival).notices
}

#[test]
fn low_food_blocks_sprinting() {
    let mut w = world(2026);
    let b = &mut w.bench;
    catch_up(b);
    sprint(b);
    assert!(b.game.player().body.sprinting, "饱腹充足时能疾跑");
    b.frame(FrameInput::default());
    // 服务端只在饮食变了才下发，这里直接改本机镜像。
    b.game.restore_hunger("standard 6");
    sprint(b);
    assert!(!b.game.player().body.sprinting, "低饱食禁止疾跑");
}

#[test]
#[ignore = "联机局不发低饱腹提示，旧单机会发（#3351）"]
fn low_food_and_starvation_emit_notices() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.game.restore_hunger("standard 6");
    let notes = sprint(b);
    assert!(notes.iter().any(|n| n.contains("无法疾跑")), "{notes:?}");
    b.game.restore_hunger("standard 0");
    let notes = sprint(b);
    assert!(notes.iter().any(|n| n.contains("极度饥饿")), "{notes:?}");
}

#[test]
#[ignore = "服务端切到创造模式不补满饱腹，旧单机会补（#3351）"]
fn creative_keeps_the_bar_full() {
    let mut w = world(2026);
    let b = &mut w.bench;
    make_hungry(b);
    creative(b);
    b.beats(100).unwrap();
    catch_up(b);
    assert_eq!(b.game.hunger_view().bar, b.game.hunger_view().max);
}
