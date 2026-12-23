//! 弩：按住右键上弦，松开不射，之后点一下才射出。帮手在 `clicks_bow`。
use super::clicks_bow::{
    aim_at, bones, catch_up, durability, hold_use, release, summon_mob, ARROW,
};
use crate::world;
use mw_net_glue::Stepper;
use mw_play::i18n::tr;

/// 按住右键到上好弦，再松开。此时不该有任何出手。
fn load(b: &mut Stepper, arrows: u32) {
    b.notices.clear();
    hold_use(b, 30);
    release(b);
    b.beats(5).unwrap();
    let loaded = tr("play.combat.crossbow_loaded");
    assert_eq!(
        b.notices.iter().filter(|n| **n == loaded).count(),
        1,
        "{:?}",
        b.notices
    );
    assert_eq!(b.count(ARROW), arrows, "上弦和松开都不射");
}

/// 点一下右键射出。
fn click_fire(b: &mut Stepper) {
    b.net.outcomes.clear();
    hold_use(b, 1);
    b.settle().unwrap();
    assert!(
        b.net.outcomes.values().all(Result::is_ok),
        "服务端拒绝：{:?}",
        b.net.outcomes
    );
    release(b);
}

#[test]
fn a_crossbow_loads_first_and_fires_on_a_later_click() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold(ARROW, 5).unwrap();
    b.hold("crossbow", 1).unwrap();
    let (_, max) = durability(b);
    b.aim([8.0, 1.62, 0.5]);
    load(b, 5);
    assert_eq!(durability(b), (max, max), "只上弦不磨损");
    click_fire(b);
    b.until("扣一支箭", |b| b.count(ARROW) == 4).unwrap();
    b.beats(30).unwrap();
    assert_eq!(b.count(ARROW), 4, "只扣一支");
    assert_eq!(durability(b), (max - 1, max), "弩磨损一次");
}

#[test]
fn a_click_before_the_string_is_set_does_not_fire() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold(ARROW, 2).unwrap();
    b.hold("crossbow", 1).unwrap();
    b.notices.clear();
    // 上弦要 1.25 秒，这里只按半秒。
    hold_use(b, 10);
    release(b);
    click_fire(b);
    b.beats(10).unwrap();
    assert_eq!(b.count(ARROW), 2);
    assert!(!b.notices.contains(&tr("play.combat.crossbow_loaded")));
}

#[test]
fn a_crossbow_bolt_hurts_a_mob_and_the_second_kills_it() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold(ARROW, 4).unwrap();
    b.hold("crossbow", 1).unwrap();
    let mob = summon_mob(b);
    // 生命 10，弩射燧石箭每支 6：一支不死，第二支倒下。
    for shot in 1..=2 {
        load(b, 5 - shot);
        assert_eq!(bones(b), 0, "第 {shot} 箭之前还没倒");
        aim_at(b, mob);
        click_fire(b);
        b.until("扣箭", |b| b.count(ARROW) == 4 - shot).unwrap();
        b.beats(30).unwrap();
        catch_up(b);
        if shot == 1 {
            assert!(b.game.actor_record(mob).is_some(), "一箭不该打死");
        }
    }
    b.beats_until("第二箭打死", 40, |b| {
        b.game.actor_record(mob).is_none() && bones(b) > 0
    })
    .unwrap();
    assert_eq!(bones(b), 1, "普通敌怪掉一根骨头");
}
