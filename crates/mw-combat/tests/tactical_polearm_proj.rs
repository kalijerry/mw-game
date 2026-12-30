//! 三叉戟、长矛冲锋、冰球与弩烟花弹底座规则确定性集成测试。

use mw_combat::*;
use mw_coord::Coord;

#[test]
fn trident_charge_release_damage_and_water_attenuation() {
    assert!(!trident_can_release(TRIDENT_MIN_CHARGE_TICKS - 1));
    assert!(trident_can_release(TRIDENT_MIN_CHARGE_TICKS));

    let s = trident_step_charge(TridentState::Idle, 5);
    assert_eq!(trident_release(s, false), None);

    let s = trident_step_charge(s, 5);
    assert_eq!(
        trident_release(s, true),
        Some(TridentState::InFlight {
            underwater: true,
            elapsed_ticks: 0,
            distance_mm: 0,
        })
    );

    let cfg = TridentThrowConfig {
        base_damage: TRIDENT_BASE_THROWN_DAMAGE,
        loyalty_level: 3,
        impaling_level: 2,
        channeling: true,
        riptide_level: 1,
    };
    let make = |charge_ticks, in_water, target_aquatic, is_thunderstorm, target_open_sky| {
        TridentImpactInput {
            config: cfg,
            charge_ticks,
            in_water,
            target_aquatic,
            is_thunderstorm,
            target_open_sky,
        }
    };
    assert_eq!(
        resolve_trident_impact(make(TRIDENT_MIN_CHARGE_TICKS - 1, false, false, true, true)),
        None
    );

    let air = resolve_trident_impact(make(TRIDENT_MIN_CHARGE_TICKS, false, true, true, true))
        .expect("达标蓄力应结算");
    assert_eq!(air.damage, 12);
    assert!(!air.underwater_attenuated);
    assert!(air.triggers_lightning);
    assert_eq!(air.loyalty_return_ticks, trident_loyalty_return_ticks(3));

    let water = resolve_trident_impact(make(TRIDENT_MIN_CHARGE_TICKS, true, true, true, false))
        .expect("水下命中应结算");
    assert_eq!(water.damage, 9);
    assert!(water.underwater_attenuated);
    assert!(!water.triggers_lightning);
}

#[test]
fn trident_loyalty_return_lightning_and_riptide_conditions() {
    assert!(!trident_triggers_lightning(false, true, true));
    assert!(!trident_triggers_lightning(true, false, true));
    assert!(!trident_triggers_lightning(true, true, false));
    assert!(trident_triggers_lightning(true, true, true));

    assert!(!trident_riptide_allowed(0, true, true));
    assert!(!trident_riptide_allowed(1, false, false));
    assert!(trident_riptide_allowed(1, true, false));
    assert!(trident_riptide_allowed(1, false, true));

    let landed = TridentState::Landed {
        embedded_at_mm: [1_000, 2_000, 3_000],
    };
    assert_eq!(trident_advance_return(landed, 0), landed);

    let mut cur = landed;
    let ticks = trident_loyalty_return_ticks(4);
    assert!(ticks > 0);
    for step in 0..ticks {
        cur = trident_advance_return(cur, 4);
        if step + 1 < ticks {
            assert!(matches!(cur, TridentState::Returning { .. }));
        }
    }
    assert_eq!(cur, TridentState::Idle);
}

#[test]
fn spear_charge_scales_with_speed_respects_cooldown_and_knockback() {
    assert_eq!(spear_charge_speed_multiplier_permille(0), 1_000);
    assert_eq!(
        spear_charge_speed_multiplier_permille(SPEAR_CHARGE_MIN_SPEED_MM_S - 1),
        1_000
    );
    let m_low = spear_charge_speed_multiplier_permille(SPEAR_CHARGE_MIN_SPEED_MM_S);
    let m_high = spear_charge_speed_multiplier_permille(20_000);
    assert!(m_high > m_low);
    assert_eq!(spear_charge_speed_multiplier_permille(1_000_000), 2_000);

    let quick = resolve_spear_charge(SpearChargeInput {
        base_damage: 6,
        speed_mm_s: SPEAR_CHARGE_MIN_SPEED_MM_S - 100,
        cooldown_remaining_ticks: 0,
        lunge_level: 2,
        hit_target: true,
    });
    assert!(!quick.charged && quick.damage == 6 && quick.knockback_force == 0);
    assert_eq!(quick.durability_cost, SPEAR_QUICK_DURABILITY_COST);

    let cooling = resolve_spear_charge(SpearChargeInput {
        base_damage: 6,
        speed_mm_s: 20_000,
        cooldown_remaining_ticks: 5,
        lunge_level: 2,
        hit_target: true,
    });
    assert!(!cooling.charged && cooling.on_cooldown && cooling.next_cooldown_ticks == 5);

    let charged = resolve_spear_charge(SpearChargeInput {
        base_damage: 10,
        speed_mm_s: 24_000,
        cooldown_remaining_ticks: 0,
        lunge_level: 2,
        hit_target: true,
    });
    assert!(charged.charged && !charged.on_cooldown && charged.damage == 23);
    assert!(charged.knockback_force > 0);
    assert_eq!(charged.durability_cost, SPEAR_CHARGE_DURABILITY_COST);
    assert_eq!(charged.next_cooldown_ticks, SPEAR_CHARGE_COOLDOWN_TICKS);

    let base: Coord = 1_000_000_000_000_000;
    let kb = spear_charge_knockback(
        [base, 0, base],
        [base + 2_000, 0, base],
        charged.knockback_force,
        0,
    );
    assert!(kb[0] > 0);
    assert_eq!(
        spear_charge_knockback([base, 0, base], [base + 2_000, 0, base], 0, 0),
        [0, 0, 0]
    );
}

#[test]
fn ice_ball_freezes_slows_and_guards_non_finite_and_far_coords() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -1.5] {
        assert_eq!(resolve_ice_ball_impact(true, true, bad), None);
    }

    let hit = resolve_ice_ball_impact(true, true, 1.0).expect("正常系数应结算");
    assert_eq!(hit.damage, ICE_BALL_BASE_DAMAGE);
    assert_eq!(hit.freeze_ticks, ICE_BALL_FREEZE_TICKS);
    assert_eq!(hit.slow_ticks, ICE_BALL_SLOW_TICKS);
    assert_eq!(hit.ice_patch_radius_mm, ICE_BALL_FREEZE_RADIUS_MM);
    assert!(hit.extinguish_fire);

    let capped = resolve_ice_ball_impact(true, false, 100.0).expect("超大系数应被钳制");
    assert_eq!(capped.ice_patch_radius_mm, ICE_BALL_MAX_RADIUS_MM);

    let base: Coord = 1_000_000_000_000_000;
    let center = [base, 0, base];
    assert!(ice_ball_water_freeze_check(
        center,
        [base + 1_500, 0, base],
        true,
        2_000
    ));
    assert!(!ice_ball_water_freeze_check(
        center,
        [base + 1_500, 0, base],
        false,
        2_000
    ));
    assert!(!ice_ball_water_freeze_check(
        center,
        [base + 3_000, 0, base],
        true,
        2_000
    ));

    let zone = ice_ball_freeze_zone(center, true, 99_999);
    assert!(zone.should_freeze && zone.radius_mm == ICE_BALL_MAX_RADIUS_MM);
}

#[test]
fn crossbow_firework_charge_spread_falloff_and_pierce() {
    let unloaded = CrossbowChargeState::Unloaded;
    assert_eq!(
        advance_crossbow_charge(unloaded, 30, false, 3, 2, true),
        unloaded
    );
    let charging = advance_crossbow_charge(unloaded, 10, true, 3, 2, true);
    assert_eq!(charging, CrossbowChargeState::Charging { ticks: 10 });
    assert_eq!(
        resolve_firework_impact(charging, [0, 0, 0], [0, 0, 0], false),
        None
    );

    let loaded = advance_crossbow_charge(
        charging,
        CROSSBOW_FIREWORK_MIN_CHARGE_TICKS,
        true,
        99,
        99,
        true,
    );
    assert_eq!(
        loaded,
        CrossbowChargeState::LoadedFirework {
            star_count: CROSSBOW_FIREWORK_MAX_STARS,
            pierce_level: CROSSBOW_FIREWORK_MAX_PIERCE,
            multishot: true,
        }
    );

    assert_eq!(
        firework_blast_radius_mm(0),
        CROSSBOW_FIREWORK_BASE_RADIUS_MM
    );
    assert!(firework_blast_radius_mm(3) > firework_blast_radius_mm(0));
    assert_eq!(firework_center_damage(0), CROSSBOW_FIREWORK_BASE_DAMAGE);

    let base: Coord = 1_000_000_000_000_000;
    let center = [base, 0, base];
    let d_center = firework_blast_damage(center, center, 3);
    let d_mid = firework_blast_damage(center, [base + 2_000, 0, base], 3);
    assert!(d_center > d_mid && d_mid > 0);
    assert_eq!(
        firework_blast_damage(center, [base + 10_000, 0, base], 3),
        0
    );

    for bad in [f32::NAN, f32::INFINITY, -0.1] {
        assert_eq!(firework_blast_damage_at_distance(bad, 3), None);
    }
    assert_eq!(
        firework_blast_damage_at_distance(0.0, 3),
        Some(firework_center_damage(3))
    );
    assert_eq!(firework_blast_damage_at_distance(20.0, 3), Some(0));

    let s = CROSSBOW_FIREWORK_MULTISHOT_SPREAD_MRAD;
    assert_eq!(
        crossbow_multishot_angles_mrad(false, s),
        [Some(0), None, None]
    );
    assert_eq!(
        crossbow_multishot_angles_mrad(true, s),
        [Some(-s), Some(0), Some(s)]
    );
    let m = CROSSBOW_FIREWORK_MAX_SPREAD_MRAD;
    assert_eq!(
        crossbow_multishot_angles_mrad(true, 9_999),
        [Some(-m), Some(0), Some(m)]
    );

    assert_eq!(firework_step_pierce(2, false), (true, 1));
    assert_eq!(firework_step_pierce(2, true), (false, 0));
    assert_eq!(firework_step_pierce(0, false), (false, 0));

    let outcome = resolve_firework_impact(loaded, center, center, false).expect("已装填应结算");
    assert_eq!(outcome.remaining_pierce, CROSSBOW_FIREWORK_MAX_PIERCE - 1);
    assert_eq!(outcome.damage, firework_center_damage(7));
}
