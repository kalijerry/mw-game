//! 敌怪分种的测试：近战僵尸类与远程骷髅类的距离、射程与冷却，期望值按规则手算。

use super::tests::{at, open_empty, Flat};
use super::*;
use mw_runtime::ActorPose;
use std::collections::BTreeSet;

/// 登记一只远程骷髅类敌怪（编号 id，位置取自 pose）。
fn adopt_archer(host: &mut CombatHost, id: u64, pose: &ActorPose) {
    let [x, y, z] = pose.pos_mm.map(|v| v.div_euclid(1_000));
    host.send(
        0,
        &format!("adopt {id} {MOB_ARCHER_KIND} {x} {y} {z} {BASE_MOB_HP} {BASE_MOB_HP} 0 -"),
    );
}

#[test]
fn archer_keeps_its_distance_and_shoots_from_range_on_its_own_cooldown() {
    let mut host = open_empty(1);
    let g = Flat { light: 0 };
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
    }];
    // 10 格外：超出射程，朝玩家走一秒 2200 毫米，不出手。
    let (far, mid, near) = (at(10_000, 0), at(6_500, 0), at(3_000, 0));
    for (id, p) in [(1, &far), (2, &mid), (3, &near)] {
        adopt_archer(&mut host, id, p);
    }
    let out = host.step_ai(2_000, 1_000, &[(1, far)], &me, &g);
    assert_eq!(out.poses[0].1.pos_mm, [7_800, 5_000, 0]);
    assert!(out.hits.is_empty());
    // 6.5 格：在 5 到 8 格的舒适带内，原地不动，但够得着，直接射击，伤害与近战一致。
    let out = host.step_ai(2_000, 1_000, &[(2, mid)], &me, &g);
    assert_eq!(out.poses[0].1.pos_mm, [6_500, 5_000, 0]);
    assert_eq!(
        out.hits,
        vec![MobHit {
            mob: 2,
            player: 3,
            damage: 2
        }]
    );
    // 冷却 2 秒：1999 毫秒后不再射，满 2 秒再射。
    assert!(host.step_ai(3_999, 0, &[(2, mid)], &me, &g).hits.is_empty());
    assert_eq!(host.step_ai(4_000, 0, &[(2, mid)], &me, &g).hits.len(), 1);
    // 3 格：太近，后退一秒 2200 毫米拉开到 5200，同时仍然射击。
    let out = host.step_ai(2_000, 1_000, &[(3, near)], &me, &g);
    assert_eq!(out.poses[0].1.pos_mm, [5_200, 5_000, 0]);
    assert_eq!(out.hits.len(), 1);
}

#[test]
fn zombie_has_no_ranged_attack_and_spawns_include_both_kinds() {
    let mut host = open_empty(1);
    let g = Flat { light: 0 };
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
    }];
    // 同样 6.5 格，近战僵尸在走近而不是射击。
    let out = host.step_ai(2_000, 1_000, &[(2, at(6_500, 0))], &me, &g);
    assert!(out.hits.is_empty());
    assert_eq!(out.poses[0].1.pos_mm, [4_300, 5_000, 0]);

    let mut kinds = BTreeSet::new();
    for i in 0..40u64 {
        let now = 5_000 * (i + 1);
        let plan = host
            .plan_spawn(now, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
            .unwrap();
        kinds.insert(plan.kind);
        host.finish_spawn(&plan, Some(100 + i), now);
        assert_eq!(host.view().enemies[&(100 + i)].kind, plan.kind);
        host.send(now, &format!("despawn {}", 100 + i));
    }
    assert_eq!(kinds, BTreeSet::from([MOB_WANDERER_KIND, MOB_ARCHER_KIND]));
}
