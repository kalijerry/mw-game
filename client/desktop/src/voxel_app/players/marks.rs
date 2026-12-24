//! 把看得见的其他玩家交给小地图。

use super::Peers;
use crate::overlay::PlayerDot;

impl Peers {
    /// 每个可见玩家最新的脚底位置和朝向。
    pub(in crate::voxel_app) fn dots(&self) -> Vec<PlayerDot> {
        let dot = |(&id, t): (&u64, &super::Track)| PlayerDot {
            id,
            feet: t.current.feet,
            yaw: t.current.yaw,
        };
        self.visible.iter().map(dot).collect()
    }
}
