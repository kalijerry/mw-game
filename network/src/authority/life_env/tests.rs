//! `life_env` 定时状态效果修正辅助的单元测试。

use super::{adjusted_fall_damage, adjusted_fire_damage, apply_effect_tick_hp, should_drown};
use mw_mod_vitals::{StatusEffects, StatusKind};

#[test]
fn fire_resist_negates_fire_and_lava_damage() {
    let mut fx = StatusEffects::new();
    assert_eq!(adjusted_fire_damage(0, &fx), 0);
    assert_eq!(adjusted_fire_damage(6, &fx), 6);

    fx.apply(StatusKind::FireResist, 0, 5_000);
    assert_eq!(adjusted_fire_damage(6, &fx), 0);
    assert_eq!(adjusted_fire_damage(u32::MAX, &fx), 0);

    // 到期后恢复正常伤害
    fx.tick(5_000);
    assert_eq!(adjusted_fire_damage(6, &fx), 6);
}

#[test]
fn slow_falling_negates_fall_damage() {
    let mut fx = StatusEffects::new();
    assert_eq!(adjusted_fall_damage(0, &fx), 0);
    assert_eq!(adjusted_fall_damage(9, &fx), 9);

    fx.apply(StatusKind::SlowFalling, 0, 3_000);
    assert_eq!(adjusted_fall_damage(9, &fx), 0);
    assert_eq!(adjusted_fall_damage(u32::MAX, &fx), 0);

    fx.tick(3_000);
    assert_eq!(adjusted_fall_damage(9, &fx), 9);
}

#[test]
fn water_breathing_prevents_drowning_only_while_active() {
    let mut fx = StatusEffects::new();
    assert!(!should_drown(1, &fx));
    assert!(!should_drown(15_000, &fx));
    assert!(should_drown(0, &fx));

    fx.apply(StatusKind::WaterBreathing, 0, 4_000);
    assert!(!should_drown(0, &fx));
    assert!(!should_drown(100, &fx));

    fx.tick(3_999);
    assert!(!should_drown(0, &fx));

    fx.tick(1);
    assert!(should_drown(0, &fx));
}

#[test]
fn regeneration_heals_and_caps_at_max_hp() {
    let mut fx = StatusEffects::new();
    // 一级再生每 2500ms 回复 1 HP，推进 10_000ms 产生 4 点回复。
    fx.apply(StatusKind::Regeneration, 0, 10_000);
    let (hp, delta) = apply_effect_tick_hp(18, 20, 10_000, &mut fx);
    assert_eq!((hp, delta), (20, 2));
    assert!(fx.is_empty());

    // 满血时回复被封顶，净变化为 0。
    fx.apply(StatusKind::Regeneration, 0, 5_000);
    let (hp, delta) = apply_effect_tick_hp(20, 20, 5_000, &mut fx);
    assert_eq!((hp, delta), (20, 0));

    // 已高于上限时不压低现有生命值。
    fx.apply(StatusKind::Regeneration, 0, 5_000);
    let (hp, delta) = apply_effect_tick_hp(24, 20, 5_000, &mut fx);
    assert_eq!((hp, delta), (24, 0));
}

#[test]
fn poison_stops_at_one_hp_and_does_not_affect_dead() {
    let mut fx = StatusEffects::new();
    // 一级中毒每 1250ms 扣 1 HP，推进 10_000ms 产生 8 点伤害。
    fx.apply(StatusKind::Poison, 0, 10_000);
    let (hp, delta) = apply_effect_tick_hp(5, 20, 10_000, &mut fx);
    assert_eq!((hp, delta), (1, -4));

    // 已在 1 HP 时继续中毒仍保留 1 HP。
    fx.apply(StatusKind::Poison, 0, 2_500);
    let (hp, delta) = apply_effect_tick_hp(1, 20, 2_500, &mut fx);
    assert_eq!((hp, delta), (1, 0));

    // 死亡状态下仍推进效果计时，但不修改 HP。
    fx.apply(StatusKind::Regeneration, 0, 5_000);
    let (hp, delta) = apply_effect_tick_hp(0, 20, 5_000, &mut fx);
    assert_eq!((hp, delta), (0, 0));
    assert!(fx.is_empty());
}

#[test]
fn combined_regeneration_and_poison_is_deterministic_across_splits() {
    let mut whole = StatusEffects::new();
    whole.apply(StatusKind::Regeneration, 0, 5_000);
    whole.apply(StatusKind::Poison, 0, 5_000);
    let (hp_whole, delta_whole) = apply_effect_tick_hp(10, 20, 5_000, &mut whole);
    // 5000ms 内：再生 +2，中毒 -4 => 净变化 -2。
    assert_eq!((hp_whole, delta_whole), (8, -2));

    let mut stepped = StatusEffects::new();
    stepped.apply(StatusKind::Regeneration, 0, 5_000);
    stepped.apply(StatusKind::Poison, 0, 5_000);
    let mut hp_step = 10;
    let mut total_delta = 0i64;
    for _ in 0..10 {
        let (next, d) = apply_effect_tick_hp(hp_step, 20, 500, &mut stepped);
        hp_step = next;
        total_delta += d;
    }
    assert_eq!((hp_step, total_delta), (hp_whole, delta_whole));
}
