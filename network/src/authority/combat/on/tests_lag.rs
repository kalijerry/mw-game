//! 联机延迟：客户端看到的生物比服务端晚，近战触达要回看它刚才的位置。

use super::attack::reached;
use super::CombatServer;

const FEET: [f64; 3] = [0.0, 0.0, 0.0];

#[test]
fn a_mob_just_knocked_away_can_still_be_hit_but_one_never_in_reach_cannot() {
    let mut combat = CombatServer::bare();
    let near = [2_000, 0, 0];
    let far = [20_000, 0, 0];
    assert!(!reached(&combat, FEET, 3, far));
    combat.trail.push(1_000, 3, near);
    assert!(reached(&combat, FEET, 3, far), "刚才还在身边");
    assert!(!reached(&combat, FEET, 4, far), "别的生物的位置不算");
    combat.trail.push(1_000, 5, far);
    assert!(!reached(&combat, FEET, 5, far), "一直够不着的仍然拒绝");
}
