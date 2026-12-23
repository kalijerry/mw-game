//! 敌怪掉进水里会浮着划回岸，追人时也一样。
use mw_runtime::{ActorPose, Coord};

use super::tests::open_empty;
use super::*;

/// 水池底在 y < 2，水填到 y = 4；`x >= 6` 是与水面齐平的岸。
struct Pool;

impl Ground for Pool {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        let land = p[1] < 2 || (p[0] >= 6 && p[1] < 5);
        Some(Cell::whole(land, !land && p[1] < 5))
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

fn run(targets: &[Target]) -> (ActorPose, Coord) {
    let mut host = open_empty(9);
    let mut pose = ActorPose {
        pos_mm: [500, 7_000, 500],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let mut lowest = pose.pos_mm[1];
    for step in 1..=300u64 {
        let out = host.step_ai(step * 50, 50, &[(1, pose)], targets, &Pool);
        for (_, next) in out.poses.into_iter().chain(out.strolls) {
            pose = next;
        }
        lowest = lowest.min(pose.pos_mm[1]);
    }
    (pose, lowest)
}

#[test]
fn a_mob_in_water_floats_and_swims_ashore() {
    let chase = [Target {
        key: 0,
        pos_mm: [9_500, 500],
        eye_y_mm: 6_600,
    }];
    for targets in [&[][..], &chase[..]] {
        let (pose, lowest) = run(targets);
        assert!(lowest < 4_500, "没有沉进水里：{lowest}");
        assert!(
            pose.pos_mm[0] >= 6_000 && pose.pos_mm[1] == 5_000,
            "没有上岸：{pose:?}"
        );
    }
}

/// 四面无岸的深水：水面在 y = 5，浮着时脚在 4.1。
struct Sea;

impl Ground for Sea {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell::whole(p[1] < 0, (0..5).contains(&p[1])))
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

#[test]
fn a_hit_in_water_still_pushes_but_less_and_never_lifts() {
    let mut host = open_empty(9);
    let start = ActorPose {
        pos_mm: [500, 4_100, 500],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    host.step_ai(50, 50, &[(1, start)], &[], &Sea);
    let (strike, hit) = host.melee_strike(100, 1, &start, None, [-1_500, 4_100, 500], false);
    assert_eq!(strike, Strike::Hit);
    let mut pose = hit.expect("有击退");
    for step in 3..=20u64 {
        for (_, next) in host.step_knockback(step * 50, &[(1, pose)], &Sea) {
            pose = next;
        }
        assert_eq!(pose.pos_mm[1], 4_100, "不离开浮水高度");
    }
    let pushed = pose.pos_mm[0] - start.pos_mm[0];
    assert!((300..2_000).contains(&pushed), "推开了 {pushed}");
    assert_eq!(pose.vel_mm_s, [0; 3]);
}
