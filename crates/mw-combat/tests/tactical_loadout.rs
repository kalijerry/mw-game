//! 特色兵器协同结算状态机确定性集成测试。

use mw_combat::tactical_loadout::{
    DefenseOutcome, IncomingHit, TacticalCooldowns, TacticalLoadout, TacticalSlot,
    CROSSBOW_FIREWORK_COOLDOWN_TICKS, ICE_BALL_COOLDOWN_TICKS, MACE_SMASH_COOLDOWN_TICKS,
    TRIDENT_THROW_COOLDOWN_TICKS, WIND_CHARGE_COOLDOWN_TICKS, WIND_LAUNCH_WINDOW_TICKS,
};
use mw_combat::{
    CrossbowChargeState, MaceSmashInput, SpearChargeInput, TotemHand, TridentState,
    CROSSBOW_FIREWORK_MIN_CHARGE_TICKS, ICE_BALL_FREEZE_TICKS, ICE_BALL_SLOW_TICKS,
    SPEAR_CHARGE_COOLDOWN_TICKS, TRIDENT_MIN_CHARGE_TICKS,
};
use mw_coord::Coord;

#[test]
fn cooldowns_advance_independently_and_saturate_at_zero() {
    let mut cd = TacticalCooldowns::new();
    for slot in TacticalSlot::ALL {
        assert!(cd.is_ready(slot));
        assert_eq!(cd.remaining(slot), 0);
    }
    cd.set(TacticalSlot::Mace, 16);
    cd.set(TacticalSlot::WindCharge, 10);
    cd.set(TacticalSlot::IceBall, 8);
    cd.advance_ticks(8);
    assert!(cd.is_ready(TacticalSlot::IceBall));
    assert_eq!(cd.remaining(TacticalSlot::WindCharge), 2);
    assert_eq!(cd.remaining(TacticalSlot::Mace), 8);
    assert!(cd.is_ready(TacticalSlot::Spear));
    cd.advance_ticks(100);
    for slot in TacticalSlot::ALL {
        assert_eq!(cd.remaining(slot), 0);
    }
}

#[test]
fn incoming_hit_priority_smash_then_totem_then_damage() {
    let mut loadout = TacticalLoadout::new();
    // 1. 重锤砸击免坠伤优先级最高，即使致命也不消耗图腾。
    let outcome = loadout.resolve_incoming_hit(IncomingHit {
        current_hp: 4,
        incoming_damage: 99,
        main_hand_has_totem: true,
        off_hand_has_totem: true,
        allow_totem: true,
        fall_negated_by_smash: true,
    });
    assert_eq!(outcome, DefenseOutcome::NegatedBySmash);

    // 2. 致命伤优先触发主手图腾免死。
    let outcome = loadout.resolve_incoming_hit(IncomingHit {
        current_hp: 10,
        incoming_damage: 10,
        main_hand_has_totem: true,
        off_hand_has_totem: true,
        allow_totem: true,
        fall_negated_by_smash: false,
    });
    match outcome {
        DefenseOutcome::SavedByTotem(t) => {
            assert_eq!(t.consumed_hand, TotemHand::Main);
            assert_eq!(t.revive_hp, 1);
            assert!(t.clear_negative_statuses);
            assert!(t.play_trigger_effect);
        }
        other => panic!("期望触发主手图腾，实际：{other:?}"),
    }

    // 3. 禁止图腾（如虚空）时直接结算致命伤。
    let outcome = loadout.resolve_incoming_hit(IncomingHit {
        current_hp: 10,
        incoming_damage: 25,
        main_hand_has_totem: true,
        off_hand_has_totem: false,
        allow_totem: false,
        fall_negated_by_smash: false,
    });
    assert_eq!(
        outcome,
        DefenseOutcome::Damaged {
            remaining_hp: 0,
            fatal: true
        }
    );

    // 4. 图腾冷却中时不再触发免死。
    loadout.cooldowns.set(TacticalSlot::Totem, 20);
    let outcome = loadout.resolve_incoming_hit(IncomingHit {
        current_hp: 5,
        incoming_damage: 12,
        main_hand_has_totem: false,
        off_hand_has_totem: true,
        allow_totem: true,
        fall_negated_by_smash: false,
    });
    assert_eq!(
        outcome,
        DefenseOutcome::Damaged {
            remaining_hp: 0,
            fatal: true
        }
    );
}

#[test]
fn wind_charge_chains_into_mace_smash_with_far_coords() {
    let base: Coord = 1_000_000_000;
    let center = [base, 64_000, -base];
    let caster = [base, 65_000, -base];

    let mut loadout = TacticalLoadout::new();
    let impulse = loadout
        .trigger_wind_charge(center, caster, 0)
        .expect("首次风弹应成功");
    assert!(impulse[1] > 0, "风弹正下方起爆应产生向上推力");
    assert_eq!(
        loadout.cooldowns.remaining(TacticalSlot::WindCharge),
        WIND_CHARGE_COOLDOWN_TICKS
    );
    assert_eq!(loadout.wind_launch_window_ticks, WIND_LAUNCH_WINDOW_TICKS);
    assert!(loadout.trigger_wind_charge(center, caster, 0).is_none());

    // 无风弹链路的对照重锤（坠落 3 格）。
    let mut plain = TacticalLoadout::new();
    let (plain_out, plain_chained) = plain
        .resolve_chained_mace_smash(MaceSmashInput {
            base_damage: 6,
            fall_mm: 3_000,
            hit_target: true,
            density_level: 1,
            breach_level: 0,
            wind_burst_level: 0,
        })
        .expect("对照重锤应就绪");
    assert!(!plain_chained);
    assert!(plain_out.smashed);

    // 有风弹链路的协同重锤（同样坠落 3 格，额外折算 +1 格）。
    let (chained_out, chained) = loadout
        .resolve_chained_mace_smash(MaceSmashInput {
            base_damage: 6,
            fall_mm: 3_000,
            hit_target: true,
            density_level: 1,
            breach_level: 0,
            wind_burst_level: 0,
        })
        .expect("协同重锤应就绪");
    assert!(chained);
    assert!(chained_out.smashed);
    assert!(chained_out.negate_fall_damage);
    assert!(chained_out.total_damage > plain_out.total_damage);
    assert_eq!(loadout.wind_launch_window_ticks, 0);
    assert_eq!(
        loadout.cooldowns.remaining(TacticalSlot::Mace),
        MACE_SMASH_COOLDOWN_TICKS
    );
}

#[test]
fn ice_ball_slow_synergizes_with_spear_charge() {
    let mut loadout = TacticalLoadout::new();
    // 非法倍率不消耗冷却。
    assert!(loadout.trigger_ice_ball(true, false, f32::NAN).is_none());
    assert!(loadout.cooldowns.is_ready(TacticalSlot::IceBall));

    let ice = loadout
        .trigger_ice_ball(true, true, 1.0)
        .expect("合法冰球应成功");
    assert!(ice.extinguish_fire);
    assert_eq!(loadout.target_slow_ticks, ICE_BALL_SLOW_TICKS);
    assert_eq!(loadout.target_freeze_ticks, ICE_BALL_FREEZE_TICKS);
    assert_eq!(
        loadout.cooldowns.remaining(TacticalSlot::IceBall),
        ICE_BALL_COOLDOWN_TICKS
    );

    let spear_in = SpearChargeInput {
        base_damage: 10,
        speed_mm_s: 12_000,
        cooldown_remaining_ticks: 0,
        lunge_level: 1,
        hit_target: true,
    };
    let mut plain = TacticalLoadout::new();
    let (plain_out, plain_syn) = plain.resolve_synergized_spear_charge(spear_in);
    assert!(!plain_syn);

    let (syn_out, syn) = loadout.resolve_synergized_spear_charge(spear_in);
    assert!(syn);
    assert!(syn_out.charged);
    assert!(syn_out.damage > plain_out.damage);
    assert_eq!(
        loadout.cooldowns.remaining(TacticalSlot::Spear),
        SPEAR_CHARGE_COOLDOWN_TICKS
    );

    // 推进至减速/霜冻与长矛冷却全部结束，协同不再触发。
    loadout.advance_ticks(ICE_BALL_SLOW_TICKS);
    assert_eq!(loadout.target_slow_ticks, 0);
    assert_eq!(loadout.target_freeze_ticks, 0);
    let (after_out, after_syn) = loadout.resolve_synergized_spear_charge(spear_in);
    assert!(!after_syn);
    assert_eq!(after_out.damage, plain_out.damage);
}

#[test]
fn trident_and_firework_crossbow_coordinate_cooldowns() {
    let mut loadout = TacticalLoadout::new();
    assert!(loadout.release_trident(false).is_none());
    loadout.step_trident_charge(TRIDENT_MIN_CHARGE_TICKS);
    let released = loadout.release_trident(false).expect("蓄力完成应可释放");
    assert!(matches!(released, TridentState::InFlight { .. }));
    assert_eq!(
        loadout.cooldowns.remaining(TacticalSlot::Trident),
        TRIDENT_THROW_COOLDOWN_TICKS
    );
    // 忠诚返还完成回到 Idle。
    for _ in 0..10 {
        loadout.advance_trident_return(3);
    }
    assert_eq!(loadout.trident_state, TridentState::Idle);

    // 弩装填烟花并在撞实体后清空装填。
    let state = loadout.advance_crossbow(CROSSBOW_FIREWORK_MIN_CHARGE_TICKS, true, 3, 2, false);
    assert!(matches!(state, CrossbowChargeState::LoadedFirework { .. }));
    let pos = [10_000 as Coord, 64_000 as Coord, -10_000 as Coord];
    let blast = loadout
        .fire_crossbow_firework(pos, pos, true)
        .expect("已装填烟花应可发射");
    assert!(blast.damage > 0);
    assert_eq!(blast.remaining_pierce, 0);
    assert_eq!(loadout.crossbow_state, CrossbowChargeState::Unloaded);
    assert_eq!(
        loadout.cooldowns.remaining(TacticalSlot::FireworkCrossbow),
        CROSSBOW_FIREWORK_COOLDOWN_TICKS
    );
}

#[test]
fn advance_ticks_is_deterministic_across_step_granularity() {
    let setup = || {
        let mut l = TacticalLoadout::new();
        l.trigger_wind_charge([0, 0, 0], [0, 1_000, 0], 0);
        l.trigger_ice_ball(true, false, 1.0);
        l.cooldowns.set(TacticalSlot::Spear, 16);
        l.cooldowns.set(TacticalSlot::Mace, 12);
        l
    };
    let mut coarse = setup();
    coarse.advance_ticks(10);

    let mut fine = setup();
    for _ in 0..10 {
        fine.advance_ticks(1);
    }
    assert_eq!(coarse, fine);
}
