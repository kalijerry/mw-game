//! 特色兵器与战术道具底座规则（重锤砸击、风弹气爆、不死图腾）确定性回归测试。

use mw_combat::{
    apply_mace_breach, mace_fall_bonus, radial_air_impulse, resolve_mace_smash, try_trigger_totem,
    wind_charge_impulse, wind_trigger_kind, MaceSmashInput, TotemHand, WindTriggerKind,
    MACE_SHOCKWAVE_BASE_FORCE, MACE_SHOCKWAVE_RADIUS_MM, MACE_SMASH_MIN_FALL_MM,
    MACE_WIND_BURST_BOUNCE_MM_S, MACE_WIND_BURST_FORCE_PER_LEVEL, TOTEM_ABSORPTION_DURATION_MS,
    TOTEM_FIRE_RES_DURATION_MS, TOTEM_REGEN_DURATION_MS, TOTEM_REVIVE_HP,
};
use mw_coord::Coord;

#[test]
fn mace_fall_bonus_follows_tiered_blocks_and_density() {
    assert_eq!(mace_fall_bonus(0, 0), 0);
    assert_eq!(mace_fall_bonus(MACE_SMASH_MIN_FALL_MM - 1, 5), 0);
    // 1.5 格（整格 = 1）：1 * 4 = 4
    assert_eq!(mace_fall_bonus(1_500, 0), 4);
    // 3 格：3 * 4 = 12
    assert_eq!(mace_fall_bonus(3_000, 0), 12);
    // 8 格：3*4 + 5*2 = 22
    assert_eq!(mace_fall_bonus(8_000, 0), 22);
    // 10 格：3*4 + 5*2 + 2*1 = 24
    assert_eq!(mace_fall_bonus(10_000, 0), 24);
    // 重坠压迫 3 级在 10 格额外 +30
    assert_eq!(mace_fall_bonus(10_000, 3), 54);
}

#[test]
fn mace_smash_negates_fall_and_triggers_wind_burst_only_on_hit() {
    let missed = resolve_mace_smash(MaceSmashInput {
        base_damage: 6,
        fall_mm: 6_000,
        hit_target: false,
        density_level: 2,
        breach_level: 2,
        wind_burst_level: 2,
    });
    assert!(!missed.smashed);
    assert_eq!(missed.total_damage, 6);
    assert!(!missed.negate_fall_damage);
    assert_eq!(missed.shockwave_force, 0);
    assert_eq!(missed.attacker_bounce_vy_mm_s, 0);

    let hit = resolve_mace_smash(MaceSmashInput {
        base_damage: 6,
        fall_mm: 6_000,
        hit_target: true,
        density_level: 2,
        breach_level: 2,
        wind_burst_level: 2,
    });
    assert!(hit.smashed);
    // 6 格：3*4 + 3*2 = 18，密度 2*6 = 12，总额外 30
    assert_eq!(hit.bonus_damage, 30);
    assert_eq!(hit.total_damage, 36);
    assert!(hit.negate_fall_damage);
    assert_eq!(hit.armor_reduction_permille, 300);
    assert_eq!(hit.shockwave_radius_mm, MACE_SHOCKWAVE_RADIUS_MM);
    assert_eq!(
        hit.shockwave_force,
        MACE_SHOCKWAVE_BASE_FORCE + 2 * MACE_WIND_BURST_FORCE_PER_LEVEL
    );
    assert_eq!(hit.attacker_bounce_vy_mm_s, 2 * MACE_WIND_BURST_BOUNCE_MM_S);
    // 破甲 300‰ 时，原本减免 10 点护甲只剩 7 点减免。
    assert_eq!(apply_mace_breach(10, hit.armor_reduction_permille), 7);
}

#[test]
fn wind_charge_impulse_is_deterministic_and_safe_at_far_coords() {
    let base: Coord = 1_000_000_000_000_000;
    let center = [base, 0, base];
    let near = [base + 500, 0, base];
    let far = [base + 4_000, 0, base];

    assert_eq!(wind_charge_impulse(center, far, false, 0), [0, 0, 0]);
    let other_v = wind_charge_impulse(center, near, false, 0);
    let caster_v = wind_charge_impulse(center, near, true, 0);
    assert!(other_v[0] > 0 && other_v[1] > 0);
    assert!(caster_v[0] >= other_v[0] && caster_v[1] >= other_v[1]);

    let immune = radial_air_impulse(center, near, 3_500, 60, 1_000);
    assert_eq!(immune, [0, 0, 0]);

    assert_eq!(
        wind_trigger_kind("stone_button"),
        Some(WindTriggerKind::Button)
    );
    assert_eq!(wind_trigger_kind("lever"), Some(WindTriggerKind::Lever));
    assert_eq!(wind_trigger_kind("wood_door"), Some(WindTriggerKind::Door));
    assert_eq!(
        wind_trigger_kind("wood_trapdoor"),
        Some(WindTriggerKind::Trapdoor)
    );
    assert_eq!(wind_trigger_kind("bell"), Some(WindTriggerKind::Bell));
    assert_eq!(wind_trigger_kind("iron_door"), None);
    assert_eq!(wind_trigger_kind("stone"), None);
}

#[test]
fn totem_prefers_main_hand_and_guards_non_lethal_or_void() {
    assert_eq!(try_trigger_totem(10, 9, true, true, true), None);
    assert_eq!(try_trigger_totem(0, 10, true, true, true), None);
    assert_eq!(try_trigger_totem(10, 10, false, false, true), None);
    assert_eq!(try_trigger_totem(10, 100, true, true, false), None);

    let main = try_trigger_totem(10, 10, true, true, true).expect("主手应触发");
    assert_eq!(main.consumed_hand, TotemHand::Main);
    assert_eq!(main.revive_hp, TOTEM_REVIVE_HP);
    assert!(main.clear_negative_statuses);
    assert!(main.play_trigger_effect);
    assert_eq!(main.buffs[0].id, "regeneration");
    assert_eq!(main.buffs[0].duration_ms, TOTEM_REGEN_DURATION_MS);
    assert_eq!(main.buffs[1].id, "absorption");
    assert_eq!(main.buffs[1].duration_ms, TOTEM_ABSORPTION_DURATION_MS);
    assert_eq!(main.buffs[2].id, "fire_resistance");
    assert_eq!(main.buffs[2].duration_ms, TOTEM_FIRE_RES_DURATION_MS);

    let off = try_trigger_totem(5, 25, false, true, true).expect("副手应触发");
    assert_eq!(off.consumed_hand, TotemHand::Off);
}
