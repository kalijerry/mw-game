//! 从 `runtime_tests` 拆出：`steady_computes_common_period_and_rejects_joints_and_bad_spans`、`guard_rejects_new_commands_but_replays_committed_receipt`。

use super::*;

#[test]
fn steady_computes_common_period_and_rejects_joints_and_bad_spans() {
    let mut set = ModuleSet::new();
    set.add(PairMod {
        first: ("base:a", Wake::EveryTick, Some(100), 4),
        second: Some(("base:b", Wake::EveryTick, Some(150), 3)),
    });
    let mut w = set.build(WorldConfig::default()).unwrap();
    let span = w.steady_span().unwrap();
    // lcm(50, 100, 150) = 300; min(400, 450) = 400 -> 1 完整周期。
    assert_eq!(
        span,
        SteadySpan {
            period_ms: 300,
            max_cycles: 1
        }
    );
    assert!(!w.skip_steady(100));
    assert!(!w.skip_steady(600));
    assert!(w.skip_steady(300));
    assert_eq!(w.now_ms(), 300);

    // 挂载联合结算后 steady_span 必须返回 None。
    let mut with_joint = ModuleSet::new();
    with_joint
        .add(PairMod {
            first: ("base:a", Wake::EveryTick, Some(50), 10),
            second: Some(("base:b", Wake::EveryTick, Some(50), 10)),
        })
        .coordinate::<Counter, Counter>("base:a", "base:b", |_, _, _| (false, false));
    assert!(with_joint
        .build(WorldConfig::default())
        .unwrap()
        .steady_span()
        .is_none());

    // 尚未到期的定时器限制跳算上界，不会跨过它。
    let mut delayed = ModuleSet::new();
    delayed.add(PairMod {
        first: ("base:a", Wake::EveryTick, Some(50), 20),
        second: Some(("base:b", Wake::At(180), Some(50), 20)),
    });
    let w = delayed.build(WorldConfig::default()).unwrap();
    assert_eq!(
        w.steady_span(),
        Some(SteadySpan {
            period_ms: 50,
            max_cycles: 3
        })
    );
}

#[test]
fn guard_rejects_new_commands_but_replays_committed_receipt() {
    let mut set = ModuleSet::new();
    set.add(PairMod {
        first: ("base:a", Wake::EveryTick, None, 0),
        second: None,
    })
    .guard(reject_even_add);
    let mut w = set.build(WorldConfig::default()).unwrap();
    let blocked = RawCmd {
        target: "base:a".into(),
        player: 1,
        op: 1,
        expected_revision: 0,
        payload: b"add".to_vec(),
    };
    assert!(matches!(w.submit(blocked), Err(CommandError::Rejected(_))));
    w.advance(1).unwrap();
    let allowed = RawCmd {
        target: "base:a".into(),
        player: 1,
        op: 2,
        expected_revision: 0,
        payload: b"add".to_vec(),
    };
    let receipt = w.submit(allowed.clone()).unwrap();
    // 推进到偶数毫秒后重放已提交命令仍直接返回原回执，不受 guard 阻拦。
    w.advance(1).unwrap();
    assert_eq!(w.submit(allowed), Ok(receipt));
}
