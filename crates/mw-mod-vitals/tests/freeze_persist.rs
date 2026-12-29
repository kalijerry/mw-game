//! 冻伤计时字段在体征域编码与差量往返中的持久化验证。

mod common;
use common::*;
use mw_mod_vitals::*;
use mw_runtime::action::Stage as _;
use mw_runtime::System;

#[test]
fn freeze_timers_roundtrip_and_zero_stays_v1_compatible() {
    let mut st = state_with(&[1]);
    let snow = Surroundings {
        in_powder_snow: true,
        ..Surroundings::default()
    };
    run(&mut st, &intent(1, tick(8_500, snow))).unwrap();
    let rec = st.rec(1).unwrap();
    assert_eq!(rec.snap.freeze_ms, 7_000);
    assert_eq!(rec.snap.freeze_tick_ms, 1_500);

    let sys = VitalsSystem::with_state(st.clone());
    let bytes = sys.save();
    let back = sys.restore(1, &bytes).unwrap();
    assert_eq!(back.state().rec(1), Some(rec));
    assert_eq!(back.save(), bytes);

    // 差量往返一致。
    let mut stage = VitalsStage::default();
    let view: &dyn VitalsRead = &st;
    use mw_runtime::Domain;
    let c = VitalsDomain::check(view, &intent(1, tick(500, snow))).unwrap();
    VitalsDomain::apply(view, &mut stage, &c.plan).unwrap();
    let decoded = VitalsStage::decode(&stage.encode()).unwrap();
    assert_eq!(decoded, stage);
    assert_eq!(decoded.get(1).unwrap().snap.freeze_tick_ms, 0);
}
