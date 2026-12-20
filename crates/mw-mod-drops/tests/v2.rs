//! 掉落域 v2：生成、按编号拾取、物品数据与守恒。

mod common;

type Data = Vec<(String, Vec<u8>)>;

use common::*;
use mw_mod_drops::*;
use mw_runtime::action::*;
use mw_runtime::System;
use std::sync::Arc;

#[test]
fn spawn_splits_stacks_assigns_ids_from_one_and_tags_keys() {
    let mut s = sys();
    let ledger = run(&mut s, &spawn(plain("gear"), 40, [0.5, 3.0, 0.5])).unwrap();
    assert_eq!(ledger.0, vec![(plain("gear"), Place::Ground(0), 40)]);
    let ids: Vec<u64> = s.iter().map(|d| d.id).collect();
    assert_eq!(ids, vec![1, 2, 3]);
    assert_eq!(s.iter().map(|d| d.count).collect::<Vec<_>>(), [16, 16, 8]);
    assert!(s.iter().all(|d| d.key == "gear" && d.item == 1));
    assert_eq!(s.rev(), 1);
    assert_eq!(
        check(&s, &spawn(plain("nope"), 1, [0.; 3])).unwrap_err(),
        Reject::Missing
    );
    assert!(check(&s, &spawn(plain("gear"), 0, [0.; 3])).is_err());
    assert!(check(&s, &spawn(plain("gear"), 16 * 65, [0.; 3])).is_err());
}

#[test]
fn drops_with_different_data_never_merge() {
    let mut s = sys().with_field(Arc::new(FlatGround(0)));
    run(&mut s, &spawn(painted("stone", 1), 3, [2.0, 1.2, 2.0])).unwrap();
    run(&mut s, &spawn(painted("stone", 2), 3, [2.0, 1.2, 2.0])).unwrap();
    run(&mut s, &spawn(painted("stone", 1), 4, [2.0, 1.2, 2.0])).unwrap();
    run(&mut s, &spawn(plain("stone"), 5, [2.0, 1.2, 2.0])).unwrap();
    for _ in 0..100 {
        s.step(0.02, &FlatGround(0), &|_| 64);
    }
    let mut got: Vec<(Data, u32)> = s.iter().map(|d| (d.data.clone(), d.count)).collect();
    got.sort();
    assert_eq!(got.len(), 3);
    assert_eq!(count_all(&s), 15);
    assert!(got.contains(&(vec![], 5)));
    assert!(got.contains(&(vec![("bag.color".into(), vec![1])], 7)));
    assert!(got.contains(&(vec![("bag.color".into(), vec![2])], 3)));
}

#[test]
fn take_by_id_leaves_neighbours_and_second_taker_sees_the_remainder() {
    let mut s = sys();
    run(&mut s, &spawn(plain("stone"), 10, [1.0, 1.0, 1.0])).unwrap();
    run(&mut s, &spawn(plain("stone"), 7, [1.01, 1.0, 1.0])).unwrap();
    let (a, b) = (s.iter().next().unwrap().id, s.iter().nth(1).unwrap().id);
    // 两个玩家按到达顺序抢同一堆：先到先得，后到读到的是已减少的余量。
    let first = run(&mut s, &take(a, 6)).unwrap();
    let second = run(&mut s, &take(a, 6)).unwrap();
    assert_eq!(first.0, vec![(plain("stone"), Place::Ground(a), -6)]);
    assert_eq!(second.0, vec![(plain("stone"), Place::Ground(a), -4)]);
    assert_eq!(s.get(a), None);
    assert_eq!(s.get(b).unwrap().count, 7, "按编号拾取不吞邻近的堆");
    assert_eq!(check(&s, &take(a, 1)).unwrap_err(), Reject::Missing);
    assert_eq!(check(&s, &take(0, 1)).unwrap_err(), Reject::Missing);
    assert!(check(&s, &take(b, 0)).is_err());
    let picked: u32 = s.snapshot().total_picked as u32;
    assert_eq!(picked, 10);
}

#[test]
fn same_stage_takes_stack_up_and_overdraw_is_rejected() {
    let mut s = sys();
    run(&mut s, &spawn(plain("stone"), 10, [1.0, 1.0, 1.0])).unwrap();
    let id = s.iter().next().unwrap().id;
    let (p1, p2) = (
        check(&s, &take(id, 6)).unwrap(),
        check(&s, &take(id, 6)).unwrap(),
    );
    let mut stage = DropsStage::default();
    DropsDomain::apply(&s as &dyn DropsRead, &mut stage, &p1.plan).unwrap();
    assert_eq!(stage.count_of(id), Some(4));
    assert_eq!(
        DropsDomain::apply(&s as &dyn DropsRead, &mut stage, &p2.plan),
        Err(Reject::Conflict)
    );
    assert_eq!(stage.count_of(id), Some(4), "拒绝时暂存不变");
}

#[test]
fn cooldown_and_stale_pin_are_rejected_without_state_change() {
    let mut s = sys();
    let throw = Intent::Spawn {
        pos: [1.0, 1.0, 1.0],
        key: plain("stone"),
        count: 3,
        vel: Some([0.0, 1.0, 0.0]),
        delay_ms: 1600,
    };
    run(&mut s, &throw).unwrap();
    let id = s.iter().next().unwrap().id;
    assert!(matches!(check(&s, &take(id, 3)), Err(Reject::Invalid(_))));
    s.step(2.0, &FlatGround(0), &|_| 64);
    let rev = s.rev();
    let checked = check(
        &s,
        &Intent::Take {
            id,
            max: 1,
            expect: Some(rev),
        },
    )
    .unwrap();
    assert_eq!(checked.writes[0].rev, rev);
    run(&mut s, &take(id, 1)).unwrap();
    let before = s.snapshot();
    let err = check(
        &s,
        &Intent::Take {
            id,
            max: 1,
            expect: Some(rev),
        },
    )
    .unwrap_err();
    assert!(
        matches!(err, Reject::Stale { expected, actual, .. } if expected == rev && actual == rev + 1)
    );
    assert_eq!(s.snapshot(), before);
}

#[test]
fn ledger_conserves_across_spawn_take_and_inventory_sides() {
    let mut s = sys();
    let mut all = Vec::new();
    all.push(run(&mut s, &spawn(painted("gear", 9), 20, [1.0, 1.0, 1.0])).unwrap());
    // 方块掉落：铸造一行对应地面新建一行。
    let mint = Ledger(vec![(
        painted("gear", 9),
        Place::Mint(Reason::BlockDrop),
        -20,
    )]);
    assert_eq!(
        Ledger::merged(all.clone().into_iter().chain([mint.clone()]))
            .check_conservation(&[Reason::BlockDrop]),
        Ok(())
    );
    s.step(0.5, &FlatGround(0), &|_| 16);
    let id = s.iter().next().unwrap().id;
    let take_ledger = run(&mut s, &take(id, 100)).unwrap();
    all.push(take_ledger);
    // 背包一侧入账由玩家域给出；只有地面一侧时合计不为 0。
    assert!(Ledger::merged(all.clone())
        .check_conservation(&[Reason::BlockDrop])
        .is_err());
    all.push(mint);
    let picked = s.snapshot().total_picked as i64;
    all.push(Ledger(vec![(
        painted("gear", 9),
        Place::Inventory(1),
        picked,
    )]));
    assert_eq!(
        Ledger::merged(all).check_conservation(&[Reason::BlockDrop]),
        Ok(())
    );
    let events: Vec<DropCollected> = s.queued_events().to_vec();
    assert_eq!(events.iter().map(|e| e.count).sum::<u32>() as i64, picked);
}
