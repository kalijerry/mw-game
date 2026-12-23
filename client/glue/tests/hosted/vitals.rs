//! 体征按游戏时间推进，和客户端帧率无关；生命与饱腹存盘重开后还在。
use super::hunger::{catch_up, make_hungry};
use super::{view, world, World};
use mw_net_glue::Stepper;

/// 头埋进石头走 4 秒游戏时间，每拍另加 `frames` 帧客户端画面，返回 (生命, 氧气)。
fn suffocate(frames: usize) -> (u32, u32) {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([0, 1, 0], "base:stone").unwrap();
    for _ in 0..80 {
        for _ in 0..frames {
            b.frame(Default::default());
        }
        b.beats(1).unwrap();
    }
    catch_up(b);
    let v = b.game.vitals_view();
    (v.health, v.air_ms)
}

#[test]
fn suffocation_damage_does_not_depend_on_the_frame_rate() {
    let a = suffocate(0);
    assert!(a.0 < 20, "头埋在方块里会受伤：{a:?}");
    assert_eq!(a, suffocate(1));
    assert_eq!(a, suffocate(3));
}

#[test]
fn health_and_hunger_survive_a_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    make_hungry(&mut b);
    b.set([0, 1, 0], "base:stone").unwrap();
    b.beats(60).unwrap();
    b.set([0, 1, 0], "base:air").unwrap();
    catch_up(&mut b);
    let read = |b: &Stepper| {
        let v = b.game.vitals_view();
        (v.health, v.air_ms, b.game.hunger_view().bar)
    };
    let kept = read(&b);
    assert!(kept.0 < 20 && kept.2 < 20, "{kept:?}");
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    catch_up(&mut b);
    assert_eq!(read(&b), kept);
}
