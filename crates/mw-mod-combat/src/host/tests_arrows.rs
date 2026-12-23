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

#[test]
fn a_stuck_arrow_stays_until_someone_walks_up_or_the_block_goes() {
    let wall = |c: [Coord; 3]| c[0] >= 3;
    let far = [[0, 0, 0]];
    let mut host = CombatHost::new(1);
    for id in [1, 2, 3] {
        let (arrow, _) = loose(&mut host, id * 1_000, Launcher::Bow).unwrap();
        host.track_arrow(id, arrow);
    }
    let flights = host.fly_arrows(500, &wall, &[]);
    assert!(matches!(flights[0].end, Some(ShotEnd::Block { .. })));
    assert!(!host.arrows_in_flight());
    assert!(host.arrows_stuck() && host.tracks_arrow(1));

    assert!(host.release_stuck(2_000, &wall, &far).is_empty());
    let at = flights[0].arrow.shot.pos_mm;
    let tip = flights[0].pose.pos_mm;
    assert!(tip[0] < 3_000, "箭头停在方块外 {at:?}");
    let near = host.release_stuck(10, &wall, &[tip]);
    assert_eq!(near.len(), 3, "走到跟前就都拔下来");
    assert!(!host.tracks_arrow(1));

    let (arrow, _) = loose(&mut host, 10_000, Launcher::Bow).unwrap();
    host.track_arrow(4, arrow);
    host.fly_arrows(500, &wall, &[]);
    assert_eq!(host.release_stuck(10, &|_| false, &far).len(), 1, "墙拆了");
    let (arrow, _) = loose(&mut host, 20_000, Launcher::Bow).unwrap();
    host.track_arrow(5, arrow);
    host.fly_arrows(500, &wall, &[]);
    assert!(host.release_stuck(59_000, &wall, &far).is_empty());
    assert_eq!(host.release_stuck(2_000, &wall, &far).len(), 1, "放久了");
}
