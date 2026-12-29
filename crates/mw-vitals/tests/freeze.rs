//! 冻伤计量槽、轻皮甲免疫、着火解冻与怕冷/耐寒倍率测试。

use mw_vitals::{
    is_light_leather_armor, is_light_leather_boots, ColdSensitivity, DamageSource, Surroundings,
    Vitals, VitalsConfig,
};

#[test]
fn damage_source_freeze_contract() {
    assert_eq!(
        DamageSource::from_code(DamageSource::Freeze.code()),
        Some(DamageSource::Freeze)
    );
    assert_eq!(DamageSource::Freeze.code(), 12);
    assert!(DamageSource::Freeze.is_environmental());
    assert!(DamageSource::Freeze.bypasses_armor());
    assert!(!DamageSource::Freeze.bypasses_protection());
    assert_eq!(DamageSource::Freeze.cause(), "冻死了");
}

#[test]
fn freeze_accumulates_deterministically_and_damages_after_full() {
    let snow = Surroundings {
        in_powder_snow: true,
        ..Surroundings::default()
    };
    let mut coarse = Vitals::default();
    let mut stepped = Vitals::default();
    let mut hits_coarse = Vec::new();
    for _ in 0..11 {
        hits_coarse.extend(coarse.tick(&snow, 1_000));
    }
    let mut hits_step = Vec::new();
    for _ in 0..220 {
        hits_step.extend(stepped.tick(&snow, 50));
    }
    assert_eq!(coarse.freeze_ms(), coarse.config().freeze_full_ms);
    assert_eq!(coarse.freeze_permille(), 1_000);
    assert_eq!(coarse.snapshot(), stepped.snapshot());
    assert_eq!(hits_coarse, hits_step);
    assert_eq!(hits_coarse.len(), 2);
    assert!(hits_coarse
        .iter()
        .all(|h| h.source == DamageSource::Freeze && h.amount == 1));
}

#[test]
fn leather_armor_immunes_and_fire_thaws_rapidly() {
    assert!(is_light_leather_armor("base:leather_helmet"));
    assert!(is_light_leather_armor("light_leather_boots"));
    assert!(!is_light_leather_armor("base:iron_chestplate"));
    assert!(is_light_leather_boots("base:leather_boots"));
    assert!(!is_light_leather_boots("base:leather_helmet"));

    let immune_snow = Surroundings {
        in_powder_snow: true,
        freeze_immune: true,
        ..Surroundings::default()
    };
    let mut protected = Vitals::default();
    assert!(protected.tick(&immune_snow, 20_000).is_empty());
    assert_eq!(protected.freeze_ms(), 0);
    assert_eq!(protected.health(), protected.max_health());

    let snow = Surroundings {
        in_powder_snow: true,
        ..Surroundings::default()
    };
    let mut v = Vitals::new(VitalsConfig::default());
    v.tick(&snow, 6_000);
    assert_eq!(v.freeze_ms(), 6_000);
    v.ignite(3_000);
    v.tick(&snow, 1_000);
    assert_eq!(v.freeze_ms(), 0, "着火应快速解冻");
}

#[test]
fn cold_sensitivity_multipliers_apply_5x_and_0x() {
    let sensitive = Surroundings {
        in_powder_snow: true,
        cold_sensitivity: ColdSensitivity::Sensitive,
        ..Surroundings::default()
    };
    let mut v = Vitals::default();
    let hits = v.tick(&sensitive, 9_000);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].source, DamageSource::Freeze);
    assert_eq!(hits[0].amount, 5);

    let resistant = Surroundings {
        in_powder_snow: true,
        cold_sensitivity: ColdSensitivity::Resistant,
        ..Surroundings::default()
    };
    let mut r = Vitals::default();
    assert!(r.tick(&resistant, 20_000).is_empty());
    assert_eq!(r.freeze_ms(), 0);
}

#[test]
fn creative_and_respawn_clear_freeze() {
    let snow = Surroundings {
        in_powder_snow: true,
        ..Surroundings::default()
    };
    let mut v = Vitals::default();
    v.tick(&snow, 4_000);
    assert!(v.is_freezing());
    v.set_invulnerable(true);
    assert_eq!(v.freeze_ms(), 0);
    v.set_invulnerable(false);
    v.tick(&snow, 4_000);
    v.apply_damage(DamageSource::Command, 99);
    v.respawn();
    assert_eq!(v.freeze_ms(), 0);
}
