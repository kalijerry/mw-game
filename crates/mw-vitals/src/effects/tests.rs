//! [`StatusEffects`] 单元测试。

use super::*;

#[test]
fn kind_code_roundtrip_and_negative_flags() {
    for kind in StatusKind::ALL {
        let code = kind.code();
        assert_eq!(StatusKind::from_code(code), Some(kind));
    }
    assert_eq!(StatusKind::from_code(0), None);
    assert_eq!(StatusKind::from_code(255), None);
    assert!(StatusKind::Poison.is_negative());
    assert!(StatusKind::Wither.is_negative());
    assert!(StatusKind::Frostbite.is_negative());
    assert!(!StatusKind::FireResist.is_negative());
    assert!(!StatusKind::ConduitPower.is_negative());
    assert!(!StatusKind::HeroOfVillage.is_negative());
}

#[test]
fn apply_prefers_higher_amplifier_and_longer_duration() {
    let mut fx = StatusEffects::new();
    assert!(!fx.apply(StatusKind::Strength, 0, 0));
    assert!(fx.is_empty());

    assert!(fx.apply(StatusKind::Strength, 0, 5_000));
    assert_eq!(fx.amplifier(StatusKind::Strength), Some(0));
    assert_eq!(fx.remaining_ms(StatusKind::Strength), 5_000);

    // 同等级更短时长不覆盖。
    assert!(!fx.apply(StatusKind::Strength, 0, 3_000));
    assert_eq!(fx.remaining_ms(StatusKind::Strength), 5_000);

    // 同等级更长时长刷新剩余时间。
    assert!(fx.apply(StatusKind::Strength, 0, 8_000));
    assert_eq!(fx.remaining_ms(StatusKind::Strength), 8_000);

    // 低等级不降级。
    assert!(fx.apply(StatusKind::Strength, 1, 2_000));
    assert_eq!(fx.amplifier(StatusKind::Strength), Some(1));
    assert_eq!(fx.remaining_ms(StatusKind::Strength), 2_000);

    assert!(!fx.apply(StatusKind::Strength, 0, 20_000));
    assert_eq!(fx.amplifier(StatusKind::Strength), Some(1));
    assert_eq!(fx.remaining_ms(StatusKind::Strength), 2_000);
}

#[test]
fn same_level_refresh_preserves_periodic_progress() {
    let mut fx = StatusEffects::new();
    assert!(fx.apply(StatusKind::Regeneration, 0, 3_000));
    let first = fx.tick(2_000);
    assert_eq!(first.heal, 0);
    assert!(fx.apply(StatusKind::Regeneration, 0, 5_000));

    let second = fx.tick(500);
    assert_eq!(second.heal, 1);
    assert_eq!(fx.remaining_ms(StatusKind::Regeneration), 4_500);
}

#[test]
fn periodic_regen_and_poison_respect_remaining_duration() {
    let mut fx = StatusEffects::new();
    // 一级再生：2500ms 一次；持续 6000ms 应触发 2 次后到期。
    assert!(fx.apply(StatusKind::Regeneration, 0, 6_000));
    // 一级中毒：1250ms 一次；持续 3000ms 应触发 2 次后到期。
    assert!(fx.apply(StatusKind::Poison, 0, 3_000));

    let t = fx.tick(10_000);
    assert_eq!(t.heal, 2);
    assert_eq!(t.poison_damage, 2);
    assert!(t.expired.contains(&StatusKind::Regeneration));
    assert!(t.expired.contains(&StatusKind::Poison));
    assert!(fx.is_empty());
}

#[test]
fn higher_amplifier_accelerates_periodic_ticks() {
    let mut fx = StatusEffects::new();
    // 二级再生：1250ms 一次。
    assert!(fx.apply(StatusKind::Regeneration, 1, 5_000));
    // 二级中毒：625ms 一次。
    assert!(fx.apply(StatusKind::Poison, 1, 2_500));

    let t = fx.tick(2_500);
    assert_eq!(t.heal, 2);
    assert_eq!(t.poison_damage, 4);
    assert_eq!(t.expired, vec![StatusKind::Poison]);
    assert!(fx.has(StatusKind::Regeneration));
    assert!(!fx.has(StatusKind::Poison));
}

#[test]
fn tick_step_size_is_deterministic() {
    let mut single = StatusEffects::new();
    let mut stepped = StatusEffects::new();
    single.apply(StatusKind::Regeneration, 1, 5_500);
    single.apply(StatusKind::Poison, 0, 4_000);
    stepped.apply(StatusKind::Regeneration, 1, 5_500);
    stepped.apply(StatusKind::Poison, 0, 4_000);

    let full = single.tick(5_000);
    let mut heal = 0;
    let mut poison = 0;
    let mut expired = Vec::new();
    for _ in 0..20 {
        let part = stepped.tick(250);
        heal += part.heal;
        poison += part.poison_damage;
        expired.extend(part.expired);
    }

    assert_eq!(heal, full.heal);
    assert_eq!(poison, full.poison_damage);
    assert_eq!(expired, full.expired);
    assert_eq!(stepped, single);
}

#[test]
fn clear_and_clear_negative() {
    let mut fx = StatusEffects::new();
    fx.apply(StatusKind::FireResist, 0, 5_000);
    fx.apply(StatusKind::NightVision, 0, 5_000);
    fx.apply(StatusKind::Poison, 0, 5_000);
    fx.apply(StatusKind::WaterBreathing, 0, 5_000);
    assert_eq!(fx.len(), 4);

    assert_eq!(fx.clear_negative(), 1);
    assert!(!fx.has(StatusKind::Poison));
    assert!(fx.has(StatusKind::FireResist));
    assert!(fx.has(StatusKind::NightVision));
    assert!(fx.has(StatusKind::WaterBreathing));

    assert!(fx.remove(StatusKind::NightVision).is_some());
    assert!(!fx.has(StatusKind::NightVision));

    fx.clear();
    assert!(fx.is_empty());
}

#[test]
fn combat_fire_fall_and_speed_modifiers() {
    let mut fx = StatusEffects::new();
    assert_eq!(fx.melee_bonus(), 0);
    assert_eq!(fx.fire_damage_multiplier(), 1.0);
    assert!(!fx.fall_damage_negated());
    assert_eq!(fx.speed_percent(), 0);

    fx.apply(StatusKind::Strength, 1, 5_000);
    fx.apply(StatusKind::FireResist, 0, 5_000);
    fx.apply(StatusKind::SlowFalling, 0, 5_000);
    fx.apply(StatusKind::Speed, 0, 5_000);

    assert_eq!(fx.melee_bonus(), 6);
    assert_eq!(fx.fire_damage_multiplier(), 0.0);
    assert!(fx.fall_damage_negated());
    assert_eq!(fx.speed_percent(), 20);

    let t = fx.tick(5_000);
    assert_eq!(t.expired.len(), 4);
    assert_eq!(fx.melee_bonus(), 0);
    assert_eq!(fx.fire_damage_multiplier(), 1.0);
    assert!(!fx.fall_damage_negated());
    assert_eq!(fx.speed_percent(), 0);
}
