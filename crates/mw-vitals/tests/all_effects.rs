//! 全量 40 种基础状态效果、瞬间效果与 Vitals 联动测试。

use mw_vitals::{DamageSource, StatusEffects, StatusKind, Surroundings, Vitals, VitalsConfig};

#[test]
fn all_40_status_kinds_roundtrip_code_and_have_unique_keys() {
    use std::collections::BTreeSet;
    assert_eq!(StatusKind::ALL.len(), 40);
    let mut keys = BTreeSet::new();
    let mut codes = BTreeSet::new();
    for kind in StatusKind::ALL {
        assert!(codes.insert(kind.code()), "duplicate code for {kind:?}");
        assert_eq!(StatusKind::from_code(kind.code()), Some(kind));
        assert!(keys.insert(kind.key()), "duplicate key for {kind:?}");
        assert!(!kind.key().is_empty());
    }
    assert_eq!(StatusKind::from_code(0), None);
    assert_eq!(StatusKind::from_code(41), None);
    assert_eq!(StatusKind::Frostbite.code(), 40);
}

#[test]
fn modifiers_cover_strength_weakness_resistance_speed_mining_and_conduit() {
    let mut fx = StatusEffects::new();
    fx.apply(StatusKind::Strength, 1, 5_000);
    fx.apply(StatusKind::Weakness, 0, 5_000);
    assert_eq!(fx.melee_bonus(), 6);
    assert_eq!(fx.melee_delta(), 2);

    fx.apply(StatusKind::Resistance, 1, 5_000);
    assert!((fx.damage_taken_multiplier() - 0.6).abs() < 1e-5);
    fx.apply(StatusKind::Resistance, 5, 5_000);
    assert_eq!(fx.damage_taken_multiplier(), 0.0);

    fx.apply(StatusKind::Speed, 0, 5_000);
    fx.apply(StatusKind::Slowness, 0, 5_000);
    fx.apply(StatusKind::DolphinsGrace, 0, 5_000);
    assert_eq!(fx.move_speed_percent(), 40);

    fx.apply(StatusKind::Haste, 0, 5_000);
    fx.apply(StatusKind::ConduitPower, 0, 5_000);
    fx.apply(StatusKind::MiningFatigue, 0, 5_000);
    assert_eq!(fx.mining_speed_percent(), 15);
    assert!(fx.water_breathing());
    assert!(fx.has_night_vision());

    fx.apply(StatusKind::JumpBoost, 1, 5_000);
    fx.apply(StatusKind::HealthBoost, 1, 5_000);
    fx.apply(StatusKind::Absorption, 0, 5_000);
    fx.apply(StatusKind::Darkness, 0, 5_000);
    assert_eq!(fx.jump_boost_level(), 2);
    assert_eq!(fx.max_health_bonus(), 8);
    assert_eq!(fx.absorption_amount(), 4);
    assert!(fx.is_blind_or_dark());
}

#[test]
fn vitals_integrates_instant_wither_poison_frostbite_health_boost_and_respawn() {
    let cfg = VitalsConfig {
        env_can_kill: true,
        ..VitalsConfig::default()
    };
    let mut v = Vitals::new(cfg.clone());
    assert!(v.apply_effect(StatusKind::InstantDamage, 0, 0));
    assert_eq!(v.health(), 14);
    assert!(v.apply_effect(StatusKind::InstantHealth, 0, 0));
    assert_eq!(v.health(), 18);

    // 生命提升提高治疗上限。
    assert!(v.apply_effect(StatusKind::HealthBoost, 0, 10_000));
    assert_eq!(v.effective_max_health(), 24);
    assert_eq!(v.heal(10), 6);
    assert_eq!(v.health(), 24);

    // 缓降免摔落伤害。
    assert!(v.apply_effect(StatusKind::SlowFalling, 0, 5_000));
    assert!(v.land(20.0).is_none());

    // 牛奶清除全部状态。
    v.clear_effects();
    assert!(v.effects().is_empty());

    // 霜冻效果触发寒颤与周期寒伤，且可被轻皮甲免疫。
    let mut frost = Vitals::new(cfg.clone());
    frost.apply_effect(StatusKind::Frostbite, 0, 5_000);
    assert!(frost.is_freezing());
    let hits = frost.tick(&Surroundings::default(), 4_500);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].source, DamageSource::Freeze);
    assert_eq!(hits[0].amount, 2);
    assert_eq!(frost.health(), 18);

    let mut shielded = Vitals::new(cfg.clone());
    shielded.apply_effect(StatusKind::Frostbite, 0, 5_000);
    let immune_env = Surroundings {
        freeze_immune: true,
        ..Surroundings::default()
    };
    assert!(shielded.tick(&immune_env, 4_500).is_empty());
    assert_eq!(shielded.health(), 20);

    // 中毒最低留 1 点生命；凋蚀可致死；重生清空全部状态。
    let mut toxic = Vitals::new(cfg.clone());
    toxic.apply_damage(DamageSource::Command, 19);
    toxic.apply_effect(StatusKind::Poison, 0, 5_000);
    toxic.tick(&Surroundings::default(), 4_000);
    assert_eq!(toxic.health(), 1);
    assert!(!toxic.is_dead());

    toxic.apply_effect(StatusKind::Wither, 0, 5_000);
    let die_hits = toxic.tick(&Surroundings::default(), 2_000);
    assert!(die_hits
        .iter()
        .any(|h| h.source == DamageSource::Wither && h.died));
    assert!(toxic.is_dead());
    toxic.respawn();
    assert!(!toxic.is_dead());
    assert!(toxic.effects().is_empty());
}

#[test]
fn frostbite_and_wither_tick_deterministically_across_step_sizes() {
    let mut whole = StatusEffects::new();
    let mut split = StatusEffects::new();
    for s in [&mut whole, &mut split] {
        s.apply(StatusKind::Wither, 1, 5_500);
        s.apply(StatusKind::Frostbite, 0, 5_000);
        s.apply(StatusKind::Hunger, 0, 4_500);
        s.apply(StatusKind::Saturation, 0, 3_500);
    }
    let full = whole.tick(6_000);
    let (mut wither, mut frost, mut hunger, mut sat) = (0, 0, 0, 0);
    for _ in 0..120 {
        let p = split.tick(50);
        wither += p.wither_damage;
        frost += p.frost_damage;
        hunger += p.hunger_drain;
        sat += p.saturation_gain;
    }
    assert_eq!(
        (wither, frost, hunger, sat),
        (
            full.wither_damage,
            full.frost_damage,
            full.hunger_drain,
            full.saturation_gain
        )
    );
    assert_eq!(split, whole);
}
