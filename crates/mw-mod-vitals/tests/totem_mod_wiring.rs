//! 不死图腾模组层接线集成测试：免死消耗、增益叠加、差量/存档编解码、步长无关性与 64 位坐标隔离。

mod common;
use common::*;
use mw_mod_vitals::*;
use mw_runtime::action::Stage as _;
use mw_runtime::{Domain, System};

fn apply_fx(st: &mut VitalsState, p: u64, kind: StatusKind, amplifier: u8, duration_ms: u64) {
    let op = Op::ApplyEffect {
        kind,
        amplifier,
        duration_ms,
    };
    run(st, &intent(p, op)).unwrap();
}

fn fx_pair(fx: &StatusEffects, kind: StatusKind) -> (Option<u8>, u64) {
    (fx.amplifier(kind), fx.remaining_ms(kind))
}

fn stage_dmg(st: &VitalsState, p: u64, amount: u32, cause: DamageSource) -> (VitalsStage, Hit) {
    let view: &dyn VitalsRead = st;
    let checked = VitalsDomain::check(view, &intent(p, dmg(amount, cause))).unwrap();
    let mut stage = VitalsStage::default();
    VitalsDomain::apply(view, &mut stage, &checked.plan).unwrap();
    let hit = *checked.plan.outcome.hits.last().expect("应产生命中记录");
    (stage, hit)
}

fn protect(
    st: &mut VitalsState,
    p: u64,
    cause: DamageSource,
    hands: (bool, bool),
    now: u64,
) -> Option<TotemHand> {
    let before = st.rec(p).unwrap().clone();
    let (mut stage, hit) = stage_dmg(st, p, 99, cause);
    assert!(hit.died);
    let used = stage.protect_lethal_hit(p, &before, hit, hands);
    commit(st, stage, now);
    used
}

#[test]
fn stage_totem_main_priority_clears_negative_and_consumes_offhand_next() {
    let mut st = state_with(&[1, 2]);
    apply_fx(&mut st, 1, StatusKind::Poison, 1, 12_000);
    apply_fx(&mut st, 1, StatusKind::Frostbite, 0, 8_000);
    let mut rec = st.rec(1).unwrap().clone();
    rec.snap.burning_ms = 4_000;
    rec.snap.freeze_ms = 3_500;
    rec.snap.freeze_tick_ms = 500;
    st.insert(1, rec, 10);

    let before = st.rec(1).unwrap().clone();
    assert_eq!(
        protect(&mut st, 1, DamageSource::Mob(7), (true, true), 1_000),
        Some(TotemHand::Main)
    );

    let after = st.rec(1).unwrap();
    let fx = after.effects();
    assert_eq!((after.health(), after.is_dead()), (1, false));
    assert_eq!(
        (after.death_seq, after.relic_done),
        (before.death_seq, before.relic_done)
    );
    assert!(!fx.has(StatusKind::Poison) && !fx.has(StatusKind::Frostbite));
    assert_eq!(
        (
            after.snap.burning_ms,
            after.snap.freeze_ms,
            after.snap.freeze_tick_ms
        ),
        (0, 0, 0)
    );
    assert_eq!(fx_pair(fx, StatusKind::Regeneration), (Some(1), 45_000));
    assert_eq!(fx_pair(fx, StatusKind::Absorption), (Some(1), 5_000));
    assert_eq!(fx_pair(fx, StatusKind::FireResist), (Some(0), 40_000));

    // 推进超过无敌帧后再测仅副手持图腾时的消耗；其他玩家不受影响。
    run(&mut st, &intent(1, tick(1_000, Surroundings::default()))).unwrap();
    assert_eq!(
        protect(&mut st, 1, DamageSource::Explosion, (false, true), 2_000),
        Some(TotemHand::Off)
    );
    assert_eq!(
        (st.rec(1).unwrap().health(), st.rec(1).unwrap().is_dead()),
        (1, false)
    );
    assert_eq!(
        (st.rec(2).unwrap().health(), st.rec(2).unwrap().death_seq),
        (20, 0)
    );

    // 再次推进超过无敌帧后，双手无图腾不再保护，死亡序号递增。
    run(&mut st, &intent(1, tick(1_000, Surroundings::default()))).unwrap();
    assert_eq!(
        protect(&mut st, 1, DamageSource::Mob(9), (false, false), 3_000),
        None
    );
    assert_eq!(
        (st.rec(1).unwrap().is_dead(), st.rec(1).unwrap().death_seq),
        (true, 1)
    );
}

#[test]
fn stage_totem_rejects_unblockable_non_lethal_missing_and_dead() {
    let st = state_with(&[1]);
    let before = st.rec(1).unwrap().clone();
    for cause in [DamageSource::Void, DamageSource::Command] {
        let (mut stage, hit) = stage_dmg(&st, 1, 99, cause);
        assert!(hit.died);
        assert_eq!(
            stage.protect_lethal_hit(1, &before, hit, (true, true)),
            None
        );
        assert!(stage.get(1).unwrap().is_dead());
    }

    let (mut non_lethal, hit) = stage_dmg(&st, 1, 5, DamageSource::Mob(1));
    assert!(!hit.died);
    assert_eq!(
        non_lethal.protect_lethal_hit(1, &before, hit, (true, true)),
        None
    );
    assert_eq!(non_lethal.get(1).unwrap().health(), 15);
    assert_eq!(
        non_lethal.protect_lethal_hit(999, &before, hit, (true, true)),
        None
    );

    let mut dead_st = state_with(&[1]);
    run(&mut dead_st, &intent(1, dmg(99, DamageSource::Mob(1)))).unwrap();
    let dead_before = dead_st.rec(1).unwrap().clone();
    let mut dead_stage = VitalsStage::default();
    let fake_hit = Hit {
        source: DamageSource::Mob(1),
        amount: 1,
        died: true,
    };
    assert_eq!(
        dead_stage.protect_lethal_hit(1, &dead_before, fake_hit, (true, true)),
        None
    );
}

#[test]
fn totem_buff_stacking_preserves_stronger_and_extends_equal() {
    let mut st = state_with(&[1]);
    apply_fx(&mut st, 1, StatusKind::Regeneration, 2, 10_000);
    apply_fx(&mut st, 1, StatusKind::Absorption, 1, 2_000);
    apply_fx(&mut st, 1, StatusKind::FireResist, 0, 60_000);

    assert_eq!(
        protect(&mut st, 1, DamageSource::Mob(4), (true, false), 1_000),
        Some(TotemHand::Main)
    );
    let fx = st.rec(1).unwrap().effects();
    // 已有更高等级再生（amp 2 > 1）保留原值；同等级吸收延长至 5_000；防火保留 60_000。
    assert_eq!(fx_pair(fx, StatusKind::Regeneration), (Some(2), 10_000));
    assert_eq!(fx_pair(fx, StatusKind::Absorption), (Some(1), 5_000));
    assert_eq!(fx_pair(fx, StatusKind::FireResist), (Some(0), 60_000));
}

#[test]
fn totem_stage_and_system_codec_roundtrip_and_reject_corrupt_payloads() {
    let mut st = state_with(&[1]);
    let before = st.rec(1).unwrap().clone();
    let (mut stage, hit) = stage_dmg(&st, 1, 99, DamageSource::Mob(2));
    assert_eq!(
        stage.protect_lethal_hit(1, &before, hit, (true, false)),
        Some(TotemHand::Main)
    );

    let encoded = stage.encode();
    assert_eq!(VitalsStage::decode(&encoded).unwrap(), stage);
    assert!(VitalsStage::decode(&[]).is_err());
    assert!(VitalsStage::decode(&encoded[..encoded.len() - 1]).is_err());
    let mut trailing = encoded.clone();
    trailing.push(0xAA);
    assert!(VitalsStage::decode(&trailing).is_err());

    // 损坏状态效果编号与非法标志（存活却标记遗物已处理）。
    let mut bad_effect = encoded.clone();
    let effect_pos = bad_effect.len() - 18;
    bad_effect[effect_pos] = 251;
    assert!(VitalsStage::decode(&bad_effect).is_err());
    let mut bad_flag = encoded.clone();
    bad_flag[60] |= 4;
    assert!(VitalsStage::decode(&bad_flag).is_err());

    commit(&mut st, stage, 1_000);
    let sys = VitalsSystem::with_state(st);
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert_eq!(restored.state().rec(1), sys.state().rec(1));
    assert!(sys.restore(1, &saved[..saved.len() - 1]).is_err());
    let mut saved_trailing = saved.clone();
    saved_trailing.push(0x01);
    assert!(sys.restore(1, &saved_trailing).is_err());
}

#[test]
fn totem_revive_effects_tick_is_step_size_independent() {
    let lava = Surroundings {
        in_lava: true,
        ..Surroundings::default()
    };
    let run_split = |steps: &[u32]| -> VitalsRec {
        let mut st = state_with(&[1]);
        assert_eq!(
            protect(&mut st, 1, DamageSource::Mob(3), (false, true), 1_000),
            Some(TotemHand::Off)
        );
        for &dt in steps {
            run(&mut st, &intent(1, tick(dt, lava))).unwrap();
        }
        st.rec(1).unwrap().clone()
    };

    let whole = run_split(&[6_000]);
    let uniform = run_split(&[500; 12]);
    let ragged = run_split(&[17, 983, 1_250, 750, 3_000]);
    assert_eq!(whole, uniform);
    assert_eq!(whole, ragged);
    assert!(
        !whole.is_dead() && whole.health() > 1,
        "再生应在熔岩中抬升生命"
    );
    assert!(
        !whole.effects().has(StatusKind::Absorption),
        "5 秒吸收应已到期"
    );
    assert_eq!(whole.effects().remaining_ms(StatusKind::FireResist), 34_000);
    assert_eq!(
        whole.effects().remaining_ms(StatusKind::Regeneration),
        39_000
    );
}

#[test]
fn totem_wiring_isolated_across_far_64bit_world_coords() {
    type WorldCoord = i64;
    let far_pos: (WorldCoord, WorldCoord, WorldCoord) = (i64::MAX / 2, 128, i64::MIN / 2);
    let near_pos: (WorldCoord, WorldCoord, WorldCoord) =
        (-1_000_000_000_000, 64, 1_000_000_000_000);
    assert_ne!(far_pos.0.checked_sub(near_pos.0), Some(0));

    let players = [(10u64, far_pos), (20u64, near_pos)];
    let mut st = state_with(&[players[0].0, players[1].0]);
    assert_eq!(
        protect(
            &mut st,
            players[0].0,
            DamageSource::Fall,
            (true, false),
            5_000
        ),
        Some(TotemHand::Main)
    );
    assert_eq!(
        (
            st.rec(players[0].0).unwrap().health(),
            st.rec(players[0].0).unwrap().death_seq
        ),
        (1, 0)
    );
    assert_eq!(
        (
            st.rec(players[1].0).unwrap().health(),
            st.rec(players[1].0).unwrap().death_seq
        ),
        (20, 0)
    );
}
