//! 联机延迟：客户端看到的生物比服务端晚，近战触达要回看它刚才的位置。

use super::reach::reached;
use super::CombatServer;

const FEET: [f64; 3] = [0.0, 0.0, 0.0];

#[test]
fn a_mob_just_knocked_away_can_still_be_hit_but_one_never_in_reach_cannot() {
    let mut combat = CombatServer::bare();
    let near = [2_000, 0, 0];
    let far = [20_000, 0, 0];
    assert!(!reached(&combat, FEET, 3, far, None));
    combat.trail.push(1_000, 3, near);
    assert!(reached(&combat, FEET, 3, far, None), "刚才还在身边");
    assert!(!reached(&combat, FEET, 4, far, None), "别的生物的位置不算");
    combat.trail.push(1_000, 5, far);
    assert!(
        !reached(&combat, FEET, 5, far, None),
        "一直够不着的仍然拒绝"
    );
}

#[test]
fn an_older_position_counts_only_when_the_swing_reports_it_truthfully() {
    let mut combat = CombatServer::bare();
    let near = [2_000, 0, 0];
    let far = [20_000, 0, 0];
    combat.trail.push(1_000, 3, near);
    combat.trail.push(3_000, 3, far);
    combat.trail.set_now(3_000);
    assert!(!reached(&combat, FEET, 3, far, None), "短回看期已过");
    assert!(reached(&combat, FEET, 3, far, Some(near)));
    // 它没去过的地方，报了也不认。
    assert!(!reached(&combat, FEET, 3, far, Some([-2_000, 0, 0])));
}
