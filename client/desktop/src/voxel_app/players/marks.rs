//! 把看得见的其他玩家交给小地图。

use super::Peers;
use crate::overlay::PlayerDot;

impl Peers {
    /// 每个可见玩家最新的脚底位置和朝向。
    pub(in crate::voxel_app) fn dots(&self) -> Vec<PlayerDot> {
        let dot = |t: &super::Track| PlayerDot {
            feet: t.current.feet.map(|v| v as f32),
            yaw: t.current.yaw,
        };
        self.visible.values().map(dot).collect()
    }
}
