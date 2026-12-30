//! 特色兵器协同结算状态机与快照编解码跨模块串联集成测试。
//! 覆盖风弹→重锤坠砸→长矛冲锋/三叉戟/弩烟花联动、快照往返逐帧续推确定性及损坏载荷拒收。

use mw_combat::tactical_loadout::*;
use mw_combat::tactical_loadout_codec::TACTICAL_CODEC_VERSION;
use mw_combat::*;
use mw_coord::Coord;

const FAR_POS: Coord = 2_500_000_000_000;
const FAR_NEG: Coord = -3_200_000_000_000;

fn roundtrip(state: &TacticalLoadout) -> TacticalLoadout {
    let bytes = state.encode();
    assert_eq!(bytes[0], TACTICAL_CODEC_VERSION);
    let decoded = TacticalLoadout::decode(&bytes).expect("合法协同快照应可解码");
    assert_eq!(decoded, *state);
    assert_eq!(decoded.encode(), bytes, "重编码字节应逐字节一致");
    decoded
}

fn mace_in(fall_mm: u64) -> MaceSmashInput {
    MaceSmashInput {
        base_damage: 6,
        fall_mm,
        hit_target: true,
        density_level: 2,
        breach_level: 1,
        wind_burst_level: 1,
    }
}

fn spear_in() -> SpearChargeInput {
    SpearChargeInput {
        base_damage: 10,
        speed_mm_s: 14_000,
        cooldown_remaining_ticks: 0,
        lunge_level: 1,
        hit_target: true,
    }
}

fn advance_pair(a: &mut TacticalLoadout, b: &mut TacticalLoadout, ticks: u32) {
    for _ in 0..ticks {
        a.advance_ticks(1);
        b.advance_ticks(1);
        assert_eq!(a, b);
    }
}

#[test]
fn full_combo_chain_round_trips_and_continues_deterministically() {
    let center: [Coord; 3] = [FAR_POS, 64_000, FAR_NEG];
    let caster: [Coord; 3] = [FAR_POS, 65_000, FAR_NEG];
    let target: [Coord; 3] = [FAR_POS + 1_000, 64_000, FAR_NEG - 500];

    // 阶段 1：风弹升空 → 快照恢复 → 推进 3 刻 → 重锤坠砸链路与免坠伤。
    let mut direct = TacticalLoadout::new();
    assert!(direct.trigger_wind_charge(center, caster, 0).expect("风弹")[1] > 0);
    assert_eq!(direct.wind_launch_window_ticks, WIND_LAUNCH_WINDOW_TICKS);
    let mut cd = direct.cooldowns;
    assert_eq!(
        cd.remaining(TacticalSlot::WindCharge),
        WIND_CHARGE_COOLDOWN_TICKS
    );

    let mut restored = roundtrip(&direct);
    advance_pair(&mut direct, &mut restored, 3);
    let (mace_d, chain_d) = direct.resolve_chained_mace_smash(mace_in(3_000)).unwrap();
    let (mace_r, chain_r) = restored.resolve_chained_mace_smash(mace_in(3_000)).unwrap();
    assert!(chain_d && mace_d.smashed && mace_d.negate_fall_damage);
    assert_eq!((mace_d, chain_d), (mace_r, chain_r));
    assert_eq!(direct.wind_launch_window_ticks, 0);
    assert_eq!(
        direct.cooldowns.remaining(TacticalSlot::Mace),
        MACE_SMASH_COOLDOWN_TICKS
    );
    let hit = IncomingHit {
        current_hp: 2,
        incoming_damage: 50,
        main_hand_has_totem: true,
        off_hand_has_totem: false,
        allow_totem: true,
        fall_negated_by_smash: mace_r.negate_fall_damage,
    };
    assert_eq!(
        direct.resolve_incoming_hit(hit),
        DefenseOutcome::NegatedBySmash
    );
    assert_eq!(
        restored.resolve_incoming_hit(hit),
        DefenseOutcome::NegatedBySmash
    );

    // 阶段 2：冰球命中 → 三叉戟半蓄力快照恢复 → 释放与引雷 → 忠诚返还。
    let ice_d = direct.trigger_ice_ball(true, true, 1.0).unwrap();
    assert_eq!(ice_d, restored.trigger_ice_ball(true, true, 1.0).unwrap());
    assert!(ice_d.extinguish_fire);
    assert_eq!(direct.target_slow_ticks, ICE_BALL_SLOW_TICKS);
    assert_eq!(direct.target_freeze_ticks, ICE_BALL_FREEZE_TICKS);
    cd = direct.cooldowns;
    assert_eq!(cd.remaining(TacticalSlot::IceBall), ICE_BALL_COOLDOWN_TICKS);

    let half = TRIDENT_MIN_CHARGE_TICKS / 2;
    direct.step_trident_charge(half);
    restored = roundtrip(&direct);
    assert!(restored.release_trident(false).is_none());
    direct.step_trident_charge(TRIDENT_MIN_CHARGE_TICKS - half);
    restored.step_trident_charge(TRIDENT_MIN_CHARGE_TICKS - half);
    assert_eq!(
        direct.release_trident(false),
        restored.release_trident(false)
    );
    cd = direct.cooldowns;
    assert_eq!(
        cd.remaining(TacticalSlot::Trident),
        TRIDENT_THROW_COOLDOWN_TICKS
    );

    let trident_in = TridentImpactInput {
        config: TridentThrowConfig {
            base_damage: TRIDENT_BASE_THROWN_DAMAGE,
            loyalty_level: 3,
            impaling_level: 2,
            channeling: true,
            riptide_level: 0,
        },
        charge_ticks: TRIDENT_MIN_CHARGE_TICKS,
        in_water: false,
        target_aquatic: true,
        is_thunderstorm: true,
        target_open_sky: true,
    };
    let hit_d = direct.resolve_trident_hit(trident_in).unwrap();
    assert_eq!(hit_d, restored.resolve_trident_hit(trident_in).unwrap());
    assert!(hit_d.triggers_lightning);

    direct.trident_state = TridentState::Landed {
        embedded_at_mm: target,
    };
    restored = roundtrip(&direct);
    for _ in 0..hit_d.loyalty_return_ticks {
        assert_eq!(
            direct.advance_trident_return(3),
            restored.advance_trident_return(3)
        );
    }
    assert_eq!(
        (direct.trident_state, restored.trident_state),
        (TridentState::Idle, TridentState::Idle)
    );

    // 阶段 3：弩烟花半蓄力快照恢复 → 穿透保留装填 → 撞实体清空 → 冰球长矛协同。
    let cb_half = CROSSBOW_FIREWORK_MIN_CHARGE_TICKS / 2;
    direct.advance_crossbow(cb_half, true, 4, 2, true);
    restored = roundtrip(&direct);
    assert!(matches!(
        restored.crossbow_state,
        CrossbowChargeState::Charging { .. }
    ));
    let cb_rem = CROSSBOW_FIREWORK_MIN_CHARGE_TICKS - cb_half;
    direct.advance_crossbow(cb_rem, true, 4, 2, true);
    restored.advance_crossbow(cb_rem, true, 4, 2, true);
    assert_eq!(direct.crossbow_state, restored.crossbow_state);

    let p_d = direct
        .fire_crossbow_firework(center, target, false)
        .unwrap();
    let p_r = restored
        .fire_crossbow_firework(center, target, false)
        .unwrap();
    assert_eq!((p_d, p_d.remaining_pierce), (p_r, 1));
    assert!(matches!(
        direct.crossbow_state,
        CrossbowChargeState::LoadedFirework { .. }
    ));
    cd = direct.cooldowns;
    assert_eq!(
        cd.remaining(TacticalSlot::FireworkCrossbow),
        CROSSBOW_FIREWORK_COOLDOWN_TICKS
    );

    restored = roundtrip(&direct);
    advance_pair(&mut direct, &mut restored, CROSSBOW_FIREWORK_COOLDOWN_TICKS);
    let solid_d = direct.fire_crossbow_firework(center, center, true).unwrap();
    let solid_r = restored
        .fire_crossbow_firework(center, center, true)
        .unwrap();
    assert_eq!((solid_d, solid_d.remaining_pierce), (solid_r, 0));
    assert_eq!(direct.crossbow_state, CrossbowChargeState::Unloaded);

    let (spear_d, syn_d) = direct.resolve_synergized_spear_charge(spear_in());
    let (spear_r, syn_r) = restored.resolve_synergized_spear_charge(spear_in());
    assert!(syn_d && spear_d.charged);
    assert_eq!((spear_d, syn_d), (spear_r, syn_r));
    assert_eq!(
        direct.cooldowns.remaining(TacticalSlot::Spear),
        SPEAR_CHARGE_COOLDOWN_TICKS
    );
    assert_eq!(direct, restored);
}

fn active_snapshot() -> TacticalLoadout {
    let mut cooldowns = TacticalCooldowns::new();
    for (idx, slot) in TacticalSlot::ALL.into_iter().enumerate() {
        cooldowns.set(slot, 12 + (idx as u32) * 5);
    }
    TacticalLoadout {
        cooldowns,
        trident_state: TridentState::Returning {
            loyalty_level: 2,
            progress_permille: 450,
        },
        crossbow_state: CrossbowChargeState::LoadedFirework {
            star_count: 3,
            pierce_level: 1,
            multishot: true,
        },
        wind_launch_window_ticks: WIND_LAUNCH_WINDOW_TICKS,
        target_slow_ticks: ICE_BALL_SLOW_TICKS,
        target_freeze_ticks: ICE_BALL_FREEZE_TICKS,
    }
}

#[test]
fn snapshot_resume_is_invariant_to_tick_granularity() {
    let raw = active_snapshot().encode();
    let mut coarse = TacticalLoadout::decode(&raw).expect("粗步长");
    let mut fine = TacticalLoadout::decode(&raw).expect("细步长");
    [5, 7, 11, 17]
        .into_iter()
        .for_each(|c| coarse.advance_ticks(c));
    for step in 1..=40 {
        fine.advance_ticks(1);
        if step % 10 == 0 {
            fine = roundtrip(&fine);
        }
    }
    assert_eq!((coarse, coarse.encode()), (fine, fine.encode()));
    let (plain, plain_syn) = TacticalLoadout::new().resolve_synergized_spear_charge(spear_in());
    assert!(!plain_syn);
    let mace_coarse = coarse.resolve_chained_mace_smash(mace_in(3_000));
    assert_eq!(mace_coarse, fine.resolve_chained_mace_smash(mace_in(3_000)));
    assert!(!mace_coarse.expect("重锤").1);
    let (spear_coarse, syn_coarse) = coarse.resolve_synergized_spear_charge(spear_in());
    let (spear_fine, syn_fine) = fine.resolve_synergized_spear_charge(spear_in());
    assert!(syn_coarse && syn_fine && spear_coarse.damage > plain.damage);
    assert_eq!((spear_coarse, coarse), (spear_fine, fine));
}

#[test]
fn full_loadout_codec_rejects_truncations_trailing_and_corrupt_fields() {
    let full = TacticalLoadout {
        trident_state: TridentState::Returning {
            loyalty_level: TRIDENT_LOYALTY_MAX_LEVEL,
            progress_permille: FULL_PERMILLE,
        },
        crossbow_state: CrossbowChargeState::LoadedFirework {
            star_count: CROSSBOW_FIREWORK_MAX_STARS,
            pierce_level: CROSSBOW_FIREWORK_MAX_PIERCE,
            multishot: true,
        },
        ..active_snapshot()
    };
    let bytes = full.encode();
    for len in 0..bytes.len() {
        assert!(TacticalLoadout::decode(&bytes[..len]).is_err());
    }
    let mut trailing = bytes.clone();
    trailing.push(0xAA);
    assert!(TacticalLoadout::decode(&trailing).is_err());
    assert!(TacticalLoadout::decode(&TacticalCooldowns::new().encode()).is_err());

    let (t_off, cb_off) = (
        1 + TacticalSlot::ALL.len() * 4,
        5 + TacticalSlot::ALL.len() * 4,
    );
    let over_permille = (FULL_PERMILLE + 1).to_le_bytes();
    let over_win = (WIND_LAUNCH_WINDOW_TICKS + 1).to_le_bytes();
    let patches: &[(&[u8], usize)] = &[
        (&[TACTICAL_CODEC_VERSION.wrapping_add(1)], 0),
        (&[9], t_off),
        (&[TRIDENT_LOYALTY_MAX_LEVEL + 1], t_off + 1),
        (&over_permille, t_off + 2),
        (&[CROSSBOW_FIREWORK_MAX_STARS + 1], cb_off + 1),
        (&[CROSSBOW_FIREWORK_MAX_PIERCE + 1], cb_off + 2),
        (&[2], cb_off + 3),
        (&over_win, cb_off + 4),
    ];
    for (patch, offset) in patches {
        let mut corrupt = bytes.clone();
        corrupt[*offset..*offset + patch.len()].copy_from_slice(patch);
        assert!(TacticalLoadout::decode(&corrupt).is_err());
    }
}
