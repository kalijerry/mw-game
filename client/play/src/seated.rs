//! 别人此刻是不是坐着：联机的位姿只带位置，按脚底是否落在驾驶座或骑乘位上判断。

use crate::vehicles::{BOAT_KIND, CART_KIND, MOUNT_KIND};
use crate::VoxelGame;
use glam::DVec3;
use mw_transport::{BOAT_SEAT_UP, CART_SEAT_UP, MOUNT_SEAT_UP};
use mw_world::BlockRegistry;

/// 离座位这么近就算坐在上面（米）。下车的人站在座位旁边，至少隔一格。
const NEAR: f64 = 0.6;

impl VoxelGame {
    /// 脚底在 `feet`（世界坐标）、站在 `deck` 这辆整车上的人，是不是坐在驾驶座、骑乘位或坐垫上。
    pub fn seated_at(&self, deck: Option<u32>, feet: DVec3) -> bool {
        if deck.is_some_and(|key| self.at_wheel(key, feet)) {
            return true;
        }
        if deck.is_none() {
            let c = mw_player::cell_at(feet);
            if self
                .block(mw_world::BlockPos::new(c.x, c.y, c.z))
                .and_then(|id| self.registry.def(id))
                .is_some_and(|d| mw_sandbox::camping::is_cushion(&d.name))
            {
                return true;
            }
        }
        self.dim.actors.active_iter().any(|r| {
            let up = match self.dim.actors.kind_name(r.kind) {
                Some(BOAT_KIND) => BOAT_SEAT_UP,
                Some(CART_KIND) => CART_SEAT_UP,
                Some(MOUNT_KIND) => MOUNT_SEAT_UP,
                _ => return false,
            };
            let at = DVec3::from(r.pose.pos_mm.map(|v| v as f64 / 1000.0));
            (at + DVec3::Y * f64::from(up)).distance(feet) < NEAR
        })
    }
}
