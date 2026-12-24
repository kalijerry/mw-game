//! 玩法包按固定步长挪动生物，画面比步长密：在两步之间补出中间位置，只管画和点选，不改台账。

use mw_runtime::ActorPose;
use mw_world::Coord;
use std::collections::BTreeMap;

/// 玩法包挪动生物的步长，毫秒。
pub(crate) const STEP_MS: u64 = 50;
const TURN: i64 = 360_000;

/// 正在补间的生物：从哪个位姿出发，哪一刻（毫秒）出发。
#[derive(Default)]
pub(crate) struct Glides(BTreeMap<u64, (ActorPose, u64)>);

impl Glides {
    /// 台账里是 `pose`，此刻该画在哪。
    pub(crate) fn shown(&self, id: u64, pose: ActorPose, now_ms: u64) -> ActorPose {
        let Some(&(from, at)) = self.0.get(&id) else {
            return pose;
        };
        let (part, whole) = (now_ms.saturating_sub(at) as i64, STEP_MS as i64);
        if part >= whole {
            return pose;
        }
        let step = |by: i64| by * part / whole;
        let turn = i64::from(pose.yaw_mdeg) - i64::from(from.yaw_mdeg);
        // 朝近的那边转。
        let turn = (turn + TURN / 2).rem_euclid(TURN) - TURN / 2;
        ActorPose {
            pos_mm: std::array::from_fn(|i| {
                let by = pose.pos_mm[i] - from.pos_mm[i];
                from.pos_mm[i] + step(by) as Coord
            }),
            yaw_mdeg: (from.yaw_mdeg + step(turn) as i32).rem_euclid(TURN as i32),
            ..pose
        }
    }
}
