//! `mw-vitals` 跨模块接线集成测试。
//!
//! 覆盖 `Vitals`、`StatusEffects`、`Snapshot`、`DamageSource`、`Surroundings`
//! 与 `tactical_totem` 之间的组合不变量与边界条件。

use mw_vitals::tactical_totem::{try_trigger_totem, TotemHand};
use mw_vitals::{
    ActiveEffect, ColdSensitivity, DamageSource, Snapshot, StatusEffects, StatusKind, Surroundings,
    Vitals, VitalsConfig,
};

#[test]
fn fire_resist_effect_blocks_lava_and_burn_until_expiry() {
    let mut v = Vitals::default();
    assert!(v.apply_effect(StatusKind::FireResist, 0, 1_500));

    let lava = Surroundings {
        in_lava: true,
        ..Surroundings::default()
    };
    let hits = v.tick(&lava, 1_000);
    assert!(hits.is_empty(), "防火生效期间熔岩不应造成伤害");
    assert!(v.burning(), "接触熔岩后仍应处于着火状态");
    assert_eq!(v.effects().remaining_ms(StatusKind::FireResist), 500);

    // 离开熔岩并让防火正好到期；到期后再烧满一个间隔必须重新掉血。
    let air = Surroundings::default();
    assert!(v.tick(&air, 500).is_empty());
    assert!(!v.effects().has(StatusKind::FireResist));
    assert!(v.burning());

    let burn_hits = v.tick(&air, 1_000);
    assert_eq!(burn_hits.len(), 1);
    assert_eq!(burn_hits[0].source, DamageSource::Fire);
    assert_eq!(burn_hits[0].amount, v.config().burn_damage);

    // 环境防火百分比超过 100 时应被钳制为 100（零伤害而非下溢）。
    let over_resist = Surroundings {
        in_lava: true,
        fire_resist: 150,
        ..Surroundings::default()
    };
    assert!(v.tick(&over_resist, 1_000).is_empty());
}

#[test]
fn water_breathing_and_conduit_power_guard_air_until_both_expire() {
    let mut v = Vitals::default();
    let dive = Surroundings {
        head_in_water: true,
        ..Surroundings::default()
    };
    v.apply_effect(StatusKind::WaterBreathing, 0, 2_000);
    v.apply_effect(StatusKind::ConduitPower, 0, 4_000);

    assert!(v.tick(&dive, 2_000).is_empty());
    assert!(!v.effects().has(StatusKind::WaterBreathing));
    assert!(v.effects().water_breathing(), "潮涌能量应继续提供水下呼吸");
    assert_eq!(v.air_ms(), v.config().max_air_ms);

    // 潮涌能量在本拍先到期，因此本拍开始消耗氧气（15_000 - 2_000 = 13_000）。
    assert!(v.tick(&dive, 2_000).is_empty());
    assert!(!v.effects().has(StatusKind::ConduitPower));
    assert_eq!(v.air_ms(), v.config().max_air_ms - 2_000);

    // 剩余氧气降到 1ms 无伤害，再降到 0ms 后过一个完整间隔触发溺水。
    let almost = v.air_ms() - 1;
    assert!(v.tick(&dive, almost).is_empty() && v.air_ms() == 1);
    assert!(v.tick(&dive, 1).is_empty() && v.air_ms() == 0);
    let drown = v.tick(&dive, v.config().drown_interval_ms);
    assert_eq!(drown.len(), 1);
    assert_eq!(drown[0].source, DamageSource::Drowning);
}

#[test]
fn frostbite_effect_respects_cold_sensitivity_and_env_kill_floor() {
    let safe_cfg = VitalsConfig {
        env_can_kill: false,
        ..VitalsConfig::default()
    };
    let mut sensitive = Vitals::new(safe_cfg);
    sensitive.apply_effect(StatusKind::Frostbite, 0, 10_000);
    let env_sensitive = Surroundings {
        cold_sensitivity: ColdSensitivity::Sensitive,
        ..Surroundings::default()
    };
    let hits = sensitive.tick(&env_sensitive, 8_000);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].source, DamageSource::Freeze);
    assert_eq!(hits[0].amount, 19, "怕冷 5× 累计 20，保留 1 HP");
    assert_eq!(sensitive.health(), 1);
    assert!(!sensitive.is_dead());

    let mut resistant = Vitals::default();
    resistant.apply_effect(StatusKind::Frostbite, 0, 5_000);
    let env_resistant = Surroundings {
        cold_sensitivity: ColdSensitivity::Resistant,
        ..Surroundings::default()
    };
    assert!(resistant.is_freezing(), "霜冻状态本身仍触发寒颤标记");
    assert!(resistant.tick(&env_resistant, 4_500).is_empty());
    assert_eq!(resistant.health(), resistant.max_health());
    assert_eq!(resistant.freeze_ms(), 0);
}

#[test]
fn periodic_effect_damage_bypasses_hit_invuln_and_resets_regen_delay() {
    let mut v = Vitals::default();
    assert!(v.apply_damage(DamageSource::Mob(3), 4).is_some());
    assert!(v.apply_damage(DamageSource::Mob(3), 4).is_none());

    // 毒伤间隔 1250ms；即使先受到常规击打进入无敌，也应正常结算并重置自然回复延迟。
    v.apply_effect(StatusKind::Poison, 0, 5_000);
    let env = Surroundings {
        regen: true,
        ..Surroundings::default()
    };
    let (hits1, heal1) = v.tick_with_heal(&env, 1_250);
    assert_eq!(hits1.len(), 1);
    assert_eq!(hits1[0].source, DamageSource::Poison);
    assert_eq!(heal1, 0);
    assert_eq!(v.health(), 15);

    // 清除中毒后再经过 3_999ms 仍不应自然回血（since_hurt_ms 被毒伤重置为 0）。
    assert_eq!(v.clear_negative_effects(), 1);
    let (hits2, heal2) = v.tick_with_heal(&env, 3_999);
    assert!(hits2.is_empty());
    assert_eq!(heal2, 0);
    let (_, heal3) = v.tick_with_heal(&env, 1);
    assert_eq!(heal3, 0, "满 4_000ms 才开始计时");
    let (_, heal4) = v.tick_with_heal(&env, 4_000);
    assert_eq!(heal4, 1);
}

#[test]
fn totem_outcome_wires_into_vitals_buffs_and_negative_cleanup() {
    let mut v = Vitals::default();
    assert!(v.apply_damage(DamageSource::Mob(1), 15).is_some());
    assert_eq!(v.health(), 5);

    v.apply_effect(StatusKind::Poison, 0, 10_000);
    v.apply_effect(StatusKind::Wither, 0, 10_000);
    v.apply_effect(StatusKind::Frostbite, 0, 10_000);
    v.apply_effect(StatusKind::NightVision, 0, 10_000);

    // 不可豁免伤害（例如虚空）即使双持图腾也不触发。
    assert!(try_trigger_totem(v.health(), 10, true, true, false).is_none());

    let outcome =
        try_trigger_totem(v.health(), 10, false, true, true).expect("副手图腾应挽救致命伤");
    assert_eq!(outcome.consumed_hand, TotemHand::Off);
    assert!(outcome.clear_negative_statuses);

    // 按图腾结果应用到 Vitals：重置生命至 revive_hp、清除负面、叠加 0 基等级增益。
    let mut snap = v.snapshot();
    snap.health = outcome.revive_hp;
    v = Vitals::from_snapshot(v.config().clone(), &snap);
    v.clear_negative_effects();
    for buff in outcome.buffs {
        let kind = match buff.id {
            "regeneration" => StatusKind::Regeneration,
            "absorption" => StatusKind::Absorption,
            "fire_resistance" => StatusKind::FireResist,
            other => panic!("unexpected totem buff id: {other}"),
        };
        assert!(v.apply_effect(kind, buff.amplifier.saturating_sub(1), buff.duration_ms));
    }

    assert_eq!(v.health(), 1);
    assert!(!v.is_dead());
    assert!(!v.effects().has(StatusKind::Poison));
    assert!(!v.effects().has(StatusKind::Wither));
    assert!(!v.effects().has(StatusKind::Frostbite));
    assert!(v.effects().has(StatusKind::NightVision), "正向状态应保留");
    assert_eq!(v.effects().absorption_amount(), 8);

    // 触发后立刻免疫熔岩，并在 1_250ms 后因二级再生回复 1 点生命。
    let lava = Surroundings {
        in_lava: true,
        ..Surroundings::default()
    };
    let (hits, healed) = v.tick_with_heal(&lava, 1_250);
    assert!(hits.is_empty());
    assert_eq!(healed, 1);
    assert_eq!(v.health(), 2);
}

#[test]
fn snapshot_roundtrip_preserves_partial_timers_and_clamps_bounds() {
    let mut fx = StatusEffects::new();
    assert!(!fx.insert_raw(ActiveEffect::new(StatusKind::Speed, 0, 0, 100)));
    assert!(!fx.insert_raw(ActiveEffect::new(StatusKind::InstantHealth, 0, 5_000, 0)));
    assert!(!fx.insert_raw(ActiveEffect::new(StatusKind::InstantDamage, 0, 5_000, 0)));
    assert!(fx.insert_raw(ActiveEffect::new(StatusKind::Regeneration, 0, 4_000, 2_000)));

    let mut original = Vitals::default();
    assert!(original.apply_damage(DamageSource::Mob(1), 6).is_some());
    *original.effects_mut() = fx;
    let snow = Surroundings {
        in_powder_snow: true,
        ..Surroundings::default()
    };
    original.tick(&snow, 500);

    // 从快照还原后，分步推进应与原实例整步推进完全一致。
    let snap = original.snapshot();
    let mut restored = Vitals::from_snapshot(original.config().clone(), &snap);
    let (hits_a, heal_a) = original.tick_with_heal(&snow, 2_000);
    let (mut hits_b, mut heal_b) = (Vec::new(), 0);
    for _ in 0..8 {
        let (h, g) = restored.tick_with_heal(&snow, 250);
        hits_b.extend(h);
        heal_b += g;
    }
    assert_eq!(hits_a, hits_b);
    assert_eq!(heal_a, heal_b);
    assert_eq!(original.snapshot(), restored.snapshot());

    // 越界快照字段应被钳制，且 dead 由 health == 0 唯一决定。
    let cfg = VitalsConfig::default();
    let over = Snapshot {
        health: 999,
        air_ms: u32::MAX,
        freeze_ms: u32::MAX,
        dead: true,
        ..Snapshot::default()
    };
    let clamped = Vitals::from_snapshot(cfg.clone(), &over);
    assert_eq!(clamped.health(), cfg.max_health);
    assert_eq!(clamped.air_ms(), cfg.max_air_ms.saturating_mul(10));
    assert_eq!(clamped.freeze_ms(), cfg.freeze_full_ms);
    assert!(!clamped.is_dead());

    let mut dead_snap = over;
    dead_snap.health = 0;
    dead_snap.dead = false;
    let mut dead = Vitals::from_snapshot(cfg, &dead_snap);
    assert!(dead.is_dead());
    assert!(!dead.apply_effect(StatusKind::Regeneration, 0, 5_000));
    assert!(!dead.apply_effect(StatusKind::InstantHealth, 0, 0));
}

#[test]
fn damage_source_codes_and_modifier_extremes_stay_bounded() {
    use DamageSource as D;
    let sources = [
        D::Other,
        D::Fall,
        D::Lava,
        D::Fire,
        D::Drowning,
        D::Suffocation,
        D::Void,
        D::Explosion,
        D::Mob(0),
        D::Turret,
        D::Command,
        D::Starvation,
        D::Freeze,
        D::Wither,
        D::Poison,
        D::Magic,
    ];
    for (idx, src) in sources.into_iter().enumerate() {
        assert_eq!(src.code(), idx as u8);
        assert_eq!(D::from_code(idx as u8), Some(src));
        assert!(!src.cause().is_empty());
        assert_eq!(src.bypasses_protection(), src == D::Command);
    }
    assert_eq!(D::from_code(sources.len() as u8), None);
    assert!(D::Poison.is_environmental() && D::Wither.is_environmental());
    assert!(D::Magic.is_environmental() && !D::Starvation.is_environmental());
    assert!(!D::Explosion.is_environmental());

    // 极端等级下移位上限为 5：再生 2500 >> 5 = 78ms，中毒 1250 >> 5 = 39 钳制到 50ms。
    let regen_min = StatusKind::Regeneration.periodic_interval_ms(u8::MAX);
    assert_eq!(regen_min, Some(78));
    assert_eq!(StatusKind::Poison.periodic_interval_ms(u8::MAX), Some(50));
    assert_eq!(StatusKind::Speed.periodic_interval_ms(0), None);
    let ih = StatusEffects::instant_health_delta(StatusKind::InstantHealth, u8::MAX);
    let id = StatusEffects::instant_health_delta(StatusKind::InstantDamage, u8::MAX);
    let noop = StatusEffects::instant_health_delta(StatusKind::Regeneration, 0);
    assert_eq!((ih, id, noop), (64, -96, 0));

    let mut fx = StatusEffects::new();
    for (k, amp) in [
        (StatusKind::Slowness, 20),
        (StatusKind::MiningFatigue, 20),
        (StatusKind::Strength, 0),
        (StatusKind::Weakness, 2),
        (StatusKind::Resistance, 10),
    ] {
        fx.apply(k, amp, 5_000);
    }
    assert_eq!(fx.move_speed_percent(), -90);
    assert_eq!(fx.mining_speed_percent(), -90);
    assert_eq!(fx.melee_delta(), -9);
    assert_eq!(fx.damage_taken_multiplier(), 0.0);
}
