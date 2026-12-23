//! 箭：出手间隔、飞行收尾和射中敌怪。

use super::*;
use mw_combat::projectile::{ArrowTier, Launcher, ShotEnd, ShotTarget};
use mw_runtime::{ActorPose, Coord};

fn loose(host: &mut CombatHost, now: u64, launcher: Launcher) -> Option<(Arrow, ActorPose)> {
    host.loose(
        now,
        1,
        launcher,
        ArrowTier::Steel,
        2_000,
        [0, 1_500, 0],
        [1, 0, 0],
    )
}

#[test]
fn shots_are_spaced_out() {
    let mut host = CombatHost::new(1);
    assert!(loose(&mut host, 0, Launcher::Bow).is_some());
    assert!(loose(&mut host, 299, Launcher::Bow).is_none());
    assert!(loose(&mut host, 300, Launcher::Crossbow).is_some());
    assert!(loose(&mut host, 1_549, Launcher::Crossbow).is_none());
    assert!(loose(&mut host, 1_550, Launcher::Crossbow).is_some());
}

#[test]
fn an_arrow_reaches_a_mob_and_leaves_the_host() {
    let mut host = CombatHost::new(1);
    let (arrow, _) = loose(&mut host, 0, Launcher::Bow).expect("shot");
    host.track_arrow(9, arrow);
    let target = ShotTarget {
        id: 4,
        min_mm: [4_000, 0, -350],
        max_mm: [4_700, 1_800, 350],
    };
    let air = |_: [Coord; 3]| false;
    let flights = host.fly_arrows(500, &air, &[target]);
    assert_eq!(flights.len(), 1);
    assert_eq!(flights[0].actor_id, 9);
    assert!(matches!(
        flights[0].end,
        Some(ShotEnd::Target { id: 4, .. })
    ));
    assert!(!host.arrows_in_flight());

    let pose = ActorPose {
        pos_mm: [4_350, 0, 0],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let (strike, pushed) = host.arrow_strike(500, 4, &pose, &flights[0].arrow);
    assert_eq!(strike, Strike::Hit);
    assert!(pushed.expect("pushed").vel_mm_s[0] > 0);
    // 钢箭 7 点，敌怪 10 点血：第二支射倒。
    let (strike, pushed) = host.arrow_strike(1_500, 4, &pose, &flights[0].arrow);
    assert!(matches!(strike, Strike::Killed { .. }));
    assert_eq!(pushed, None);
}
