//! 敌怪出手时叠在走动姿势上的关节量：收身扑击、拉弓、震荡者蓄力。

use super::pose::Joints;
use super::{Species, UNIT};
use crate::voxel::actor_anim::ActorAnim;

/// 按 `anim` 的出手量改 `joints`；次序同 [`Joints`]。没在出手时原样不动。
pub(super) fn apply(species: Species, anim: &ActorAnim, joints: &mut Joints) {
    let (coil, lunge, t) = (anim.coil, anim.lunge, anim.clock);
    if coil == 0.0 && lunge == 0.0 {
        return;
    }
    let [_, nod, wag, _, leg_a, leg_b, wing, _, sink, hover] = joints;
    let mut shift = 0.0;
    match species {
        Species::Crawler | Species::Glider => {
            // 先压低收腿，再蹿起来，前腿前伸后腿后蹬。
            *leg_a += 0.35 * coil + 0.9 * lunge;
            *leg_b += 0.35 * coil + 0.9 * lunge;
            *nod += -0.4 * coil + 0.45 * lunge;
            shift = (-5.0 * coil + 12.0 * lunge) * UNIT;
            if species == Species::Glider {
                *wing += 1.1 * coil + 0.6 * lunge;
            }
        }
        // 右臂抡起来再劈下去。
        Species::Wanderer => {
            *wing += -1.1 * coil + 1.9 * lunge;
            *nod += -0.3 * lunge;
            shift = (-4.0 * coil + 5.0 * lunge) * UNIT;
        }
        // 持弓的左臂前举，右臂后拉；松弦时一抖。
        Species::Archer => {
            *wing += -1.4 * coil + 0.35 * lunge;
            *nod += 0.15 * coil;
        }
        Species::Shocker => {
            *nod -= 0.6 * coil;
            *wag += (t * 30.0).sin() * 0.8 * coil;
            *leg_a += 0.3 * coil;
            *leg_b += 0.3 * coil;
            shift = ((t * 45.0).sin() * 2.0 - 3.0) * coil * UNIT;
            *hover += 8.0 * coil * UNIT;
        }
        _ => {}
    }
    *sink += shift;
    *hover += shift;
}
