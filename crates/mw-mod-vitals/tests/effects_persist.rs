//! 状态效果在体征域操作、差量往返、存档持久化与损坏拒绝中的回归测试。

mod common;
use common::*;
use mw_mod_vitals::*;
use mw_runtime::action::Stage as _;
use mw_runtime::{Domain, System};

#[test]
fn status_effects_persist_across_save_restore_and_stage_roundtrip() {
    let mut st = state_with(&[1]);
    run(
        &mut st,
        &intent(
            1,
            Op::ApplyEffect {
                kind: StatusKind::FireResist,
                amplifier: 0,
                duration_ms: 15_000,
            },
        ),
    )
    .unwrap();
    run(
        &mut st,
        &intent(
            1,
            Op::ApplyEffect {
                kind: StatusKind::Frostbite,
                amplifier: 1,
                duration_ms: 9_000,
            },
        ),
    )
    .unwrap();
    // 推进 1_250ms 以同时保存剩余时长与周期累计进度。
    run(&mut st, &intent(1, tick(1_250, Surroundings::default()))).unwrap();

    let rec = st.rec(1).unwrap().clone();
    assert_eq!(rec.effects().remaining_ms(StatusKind::FireResist), 13_750);
    assert_eq!(rec.effects().remaining_ms(StatusKind::Frostbite), 7_750);
    assert_eq!(rec.effects().amplifier(StatusKind::Frostbite), Some(1));

    let sys = VitalsSystem::with_state(st.clone());
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.state().rec(1), Some(&rec));
    assert_eq!(restored.save(), saved);

    // 牛奶桶清除全部状态并回到与空状态完全一致的编码。
    let mut cleared = st.clone();
    run(&mut cleared, &intent(1, Op::ClearEffects)).unwrap();
    assert!(cleared.rec(1).unwrap().effects().is_empty());

    // 差量往返保持一致。
    let mut stage = VitalsStage::default();
    let view: &dyn VitalsRead = &st;
    let c = VitalsDomain::check(
        view,
        &intent(
            1,
            Op::RemoveEffect {
                kind: StatusKind::FireResist,
            },
        ),
    )
    .unwrap();
    VitalsDomain::apply(view, &mut stage, &c.plan).unwrap();
    let decoded = VitalsStage::decode(&stage.encode()).unwrap();
    assert_eq!(decoded, stage);
    assert!(!decoded
        .get(1)
        .unwrap()
        .effects()
        .has(StatusKind::FireResist));
    assert!(decoded.get(1).unwrap().effects().has(StatusKind::Frostbite));
}

#[test]
fn corrupt_effect_bytes_are_rejected() {
    let mut st = state_with(&[1]);
    run(
        &mut st,
        &intent(
            1,
            Op::ApplyEffect {
                kind: StatusKind::Speed,
                amplifier: 0,
                duration_ms: 5_000,
            },
        ),
    )
    .unwrap();
    let sys = VitalsSystem::with_state(st);
    let mut bytes = sys.save();
    // 截断末尾。
    bytes.pop();
    assert!(sys.restore(1, &bytes).is_err());

    // 非法效果编号。
    let mut bad_code = sys.save();
    let idx = bad_code.len() - 18;
    bad_code[idx] = 250;
    assert!(sys.restore(1, &bad_code).is_err());
}

#[test]
fn op_tick_respects_fire_resist_and_water_breathing_and_step_determinism() {
    let mut whole = state_with(&[1]);
    let mut split = state_with(&[1]);
    for st in [&mut whole, &mut split] {
        run(
            st,
            &intent(
                1,
                Op::ApplyEffect {
                    kind: StatusKind::FireResist,
                    amplifier: 0,
                    duration_ms: 6_000,
                },
            ),
        )
        .unwrap();
        run(
            st,
            &intent(
                1,
                Op::ApplyEffect {
                    kind: StatusKind::WaterBreathing,
                    amplifier: 0,
                    duration_ms: 6_000,
                },
            ),
        )
        .unwrap();
    }
    let hazard = Surroundings {
        in_lava: true,
        head_in_water: true,
        ..Surroundings::default()
    };
    run(&mut whole, &intent(1, tick(5_000, hazard))).unwrap();
    for _ in 0..10 {
        run(&mut split, &intent(1, tick(500, hazard))).unwrap();
    }
    assert_eq!(whole.rec(1).unwrap().health(), 20);
    assert_eq!(whole.rec(1).unwrap().air_ms(), 15_000);
    assert_eq!(whole.rec(1), split.rec(1));
}
