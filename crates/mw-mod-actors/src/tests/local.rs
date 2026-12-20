//! 单机就地快路径与 `check → apply → commit` 结果一致，以及新增的位姿、转向、纯步进操作。

use super::*;
use mw_runtime::{ActorPose, Par};

fn local(s: &mut ActorsState, op: Op) -> Result<Vec<ActorEvent>, Reject> {
    s.run_local(&op, Par::serial())
}

fn script() -> Vec<Op> {
    let pose = ActorPose {
        pos_mm: [9_000, 0, 9_000],
        vel_mm_s: [0; 3],
        yaw_mdeg: 90_000,
    };
    vec![
        Op::Spawn {
            kind: "base:cow".into(),
            pos_mm: [1_000; 3],
            residency: None,
        },
        Op::Spawn {
            kind: "base:cow".into(),
            pos_mm: [2_000; 3],
            residency: Some(Residency::Ephemeral),
        },
        Op::SetPose { id: 1, pose },
        Op::SetNextTurn {
            id: 0,
            next_turn_ms: u64::MAX,
        },
        Op::Step { until_ms: 5_000 },
        Op::Despawn { id: 1 },
        Op::Step { until_ms: 9_000 },
    ]
}

#[test]
fn local_path_matches_domain_path() {
    let (mut a, mut b) = (state(), state());
    for op in script() {
        let via_domain = run(&mut a, op.clone());
        let via_local = local(&mut b, op);
        assert_eq!(via_domain.is_ok(), via_local.is_ok());
    }
    assert_eq!(a.book, b.book);
    assert_eq!(a.clock_ms, b.clock_ms);
    assert_eq!(a.entity_revs, b.entity_revs);
}

#[test]
fn spawn_residency_override_and_missing_targets() {
    let mut s = state();
    local(
        &mut s,
        Op::Spawn {
            kind: "base:cow".into(),
            pos_mm: [0; 3],
            residency: Some(Residency::Ephemeral),
        },
    )
    .unwrap();
    assert_eq!(s.book.get(0).unwrap().residency, Residency::Ephemeral);
    let pose = s.book.get(0).unwrap().pose;
    assert_eq!(
        local(&mut s, Op::SetPose { id: 9, pose }),
        Err(Reject::Missing)
    );
    assert_eq!(
        local(
            &mut s,
            Op::SetNextTurn {
                id: 9,
                next_turn_ms: 1
            }
        ),
        Err(Reject::Missing)
    );
    // 位姿不变：成功但没有事件。
    assert_eq!(local(&mut s, Op::SetPose { id: 0, pose }), Ok(vec![]));
}

#[test]
fn step_is_split_invariant_and_never_goes_back() {
    let (mut a, mut b) = (state(), state());
    for s in [&mut a, &mut b] {
        spawn(s, "base:cow", [0; 3]);
    }
    local(&mut a, Op::Step { until_ms: 8_000 }).unwrap();
    for t in [1_000, 2_500, 8_000] {
        local(&mut b, Op::Step { until_ms: t }).unwrap();
    }
    assert_eq!(a.book, b.book);
    assert_eq!(
        local(&mut a, Op::Step { until_ms: 1 }),
        Err(Reject::Invalid("推进目标早于当前时刻"))
    );
    assert_eq!(a.clock_ms, 8_000);
}
