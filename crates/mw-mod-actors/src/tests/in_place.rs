//! 原地执行与“核对、叠加、提交”三步逐操作对照。

use super::{chunk, spec};
use crate::*;
use mw_runtime::{coord, ActorPose, ChunkPos, Domain, Reject, Residency};

/// 走三步路径，返回本次事件。
fn staged(s: &mut ActorsState, intent: &Intent) -> Result<Vec<ActorEvent>, Reject> {
    let checked = ActorsDomain::check(&*s, intent)?;
    let mut stage = ActorsStage::default();
    ActorsDomain::apply(&*s, &mut stage, &checked.plan)?;
    commit(s, stage);
    Ok(s.take_events())
}

/// 按当前状态出一个操作：多数指向活着的个体，少数指向不存在的编号。
fn op(s: &ActorsState, n: u64) -> Op {
    let alive: Vec<u64> = s.book().active().map(|r| r.id).collect();
    let id = match alive.len() as u64 {
        0 => 9_999,
        _ if n / 23 % 8 == 0 => 9_999,
        len => alive[(n / 11 % len) as usize],
    };
    let at = |k: u64| coord((n / k % 97) as i32 * 1_000 - 48_000);
    let near: Vec<ChunkPos> = (0..9 - n / 29 % 3)
        .map(|i| chunk(i as i32 % 3 - 1, i as i32 / 3 - 1))
        .collect();
    match n % 11 {
        0 => Op::Spawn {
            kind: ["base:cow", "base:moth", "base:mob_test", "base:none"][(n / 7 % 4) as usize]
                .into(),
            pos_mm: [at(3), coord(0), at(5)],
        },
        1 => Op::SpawnWith {
            kind: "base:cow".into(),
            pos_mm: [at(3), coord(0), at(5)],
            residency: Residency::Ephemeral,
        },
        2 => Op::Despawn { id },
        3 => Op::Park {
            region: chunk((n / 3 % 3) as i32 - 1, 0),
        },
        4 => Op::Unpark {
            region: chunk((n / 3 % 3) as i32 - 1, 0),
        },
        5 => Op::SetNextTurn {
            id,
            next_turn_ms: n % 5_000,
        },
        6 => Op::Resume {
            clock_ms: s.clock_ms() + n % 300,
        },
        7 => Op::Advance {
            until_ms: (s.clock_ms() + n / 31 % 900).saturating_sub(100),
            loaded_regions: near.clone(),
            sim_regions: (n / 13 % 2 == 0).then(|| near[..near.len() / 2].to_vec()),
        },
        _ => Op::SetPose {
            id,
            pose: ActorPose {
                pos_mm: [at(3), coord(0), at(5)],
                vel_mm_s: [(n / 17 % 900) as i32, 0, 0],
                yaw_mdeg: (n / 19 % 360_000) as i32,
            },
        },
    }
}

#[test]
fn in_place_matches_staged_commit() {
    let keep = spec(Residency::Persistent);
    let kinds = [
        ("base:cow", keep),
        ("base:moth", spec(Residency::Ephemeral)),
        ("base:mob_test", keep),
    ];
    let mut a = ActorsState::new(7, &kinds).unwrap();
    let mut b = a.clone();
    let mut n = 0x9e37_79b9_u64;
    // 每类操作各成功几次；推进另数真正挪动了个体的次数。
    let (mut done, mut refused, mut stepped) = ([0; 11], 0, 0);
    for round in 0..4_000 {
        n = n
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let mut intent = Intent::new(op(&b, n >> 20));
        if round % 17 == 0 {
            intent.expect_rev = Some(b.rev() / 2);
        }
        let before = b.clone();
        let (x, y) = (staged(&mut a, &intent), execute(&mut b, &intent));
        assert_eq!(x, y, "第 {round} 步 {intent:?}");
        if y.is_err() {
            refused += 1;
            assert_eq!(
                encode_group(&before),
                encode_group(&b),
                "被拒绝时不能改状态"
            );
            assert_eq!(before.rev(), b.rev());
        } else {
            done[((n >> 20) % 11) as usize] += 1;
            let moved = |e: &ActorEvent| matches!(e, ActorEvent::Moved { .. });
            let advance = matches!(intent.op, Op::Advance { .. });
            stepped += usize::from(advance && y.iter().flatten().any(moved));
        }
        assert_eq!(a.book(), b.book(), "第 {round} 步");
        assert_eq!((a.clock_ms(), a.rev()), (b.clock_ms(), b.rev()));
        assert_eq!(a.entity_revs, b.entity_revs);
        assert_eq!(b.pending_events(), 0);
    }
    assert_eq!(encode_group(&a), encode_group(&b));
    assert!(refused > 200, "拒绝 {refused}");
    assert!(done.iter().all(|&k| k > 100), "各类成功次数 {done:?}");
    assert!(stepped > 100, "挪动了个体的推进 {stepped}");
}
