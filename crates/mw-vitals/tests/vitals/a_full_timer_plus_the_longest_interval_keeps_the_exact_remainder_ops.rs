//! 从 `vitals` 拆出：`a_full_timer_plus_the_longest_interval_keeps_the_exact_remainder`、`long_regeneration_includes_the_partial_interval_and_caps_at_max_health`、`a_fresh_respawn_is_safe_for_five_seconds` 等。

use super::*;

#[test]
fn a_full_timer_plus_the_longest_interval_keeps_the_exact_remainder() {
    let mut v = Vitals::new(VitalsConfig {
        suffocate_interval_ms: 10,
        invuln_ms: 0,
        ..Default::default()
    });
    let env = Surroundings {
        head_in_solid: true,
        ..Default::default()
    };
    v.set_invulnerable(true);
    assert!(v.tick(&env, u32::MAX).is_empty());
    v.set_invulnerable(false);
    // (10 + 4_294_967_295) % 10 == 5，接下来还有 5 毫秒。
    assert!(v.tick(&env, 4).is_empty());
    assert_eq!(v.tick(&env, 1).len(), 1);
    assert_eq!(v.tick(&env, 20).len(), 2);
}

#[test]
fn long_regeneration_includes_the_partial_interval_and_caps_at_max_health() {
    let mut v = Vitals::new(VitalsConfig {
        max_health: u32::MAX,
        regen_delay_ms: 0,
        regen_interval_ms: 10,
        ..Default::default()
    });
    let env = Surroundings {
        regen: true,
        ..Default::default()
    };
    v.restore("1 1");
    v.tick(&env, 9);
    v.tick(&env, u32::MAX);
    assert_eq!(v.health(), 1 + 429_496_730);
    v.tick(&env, 6);
    assert_eq!(v.health(), 2 + 429_496_730);

    let mut limited = Vitals::new(VitalsConfig {
        regen_interval_ms: 0,
        ..Default::default()
    });
    limited.restore("1 1");
    limited.tick(&env, u32::MAX);
    assert_eq!(limited.health(), limited.max_health());
}

#[test]
fn a_fresh_respawn_is_safe_for_five_seconds() {
    let mut v = Vitals::new(VitalsConfig::default());
    v.apply_damage(DamageSource::Fall, 99);
    assert!(v.is_dead());
    v.respawn();
    assert!(v.apply_damage(DamageSource::Mob(1), 2).is_none());
    v.tick(&Surroundings::default(), 4_999);
    assert!(v.apply_damage(DamageSource::Mob(1), 2).is_none());
    v.tick(&Surroundings::default(), 1);
    assert!(v.apply_damage(DamageSource::Mob(1), 2).is_some());
}

#[test]
fn damage_source_armor_bypass_classification() {
    for src in [
        DamageSource::Mob(1),
        DamageSource::Turret,
        DamageSource::Explosion,
        DamageSource::Fire,
        DamageSource::Lava,
        DamageSource::Other,
    ] {
        assert!(!src.bypasses_armor(), "{src:?} 应受护甲减伤");
    }
    for src in [
        DamageSource::Fall,
        DamageSource::Drowning,
        DamageSource::Suffocation,
        DamageSource::Void,
        DamageSource::Command,
        DamageSource::Starvation,
    ] {
        assert!(src.bypasses_armor(), "{src:?} 应穿透护甲");
    }
}

#[test]
fn fire_resist_halves_lava_damage() {
    let mut bare = Vitals::new(VitalsConfig::default());
    let mut suited = bare.clone();
    let lava = Surroundings {
        in_lava: true,
        ..Surroundings::default()
    };
    let proof = Surroundings {
        fire_resist: 50,
        ..lava
    };
    assert_eq!(bare.tick(&lava, 1)[0].amount, 4);
    assert_eq!(suited.tick(&proof, 1)[0].amount, 2);
}
