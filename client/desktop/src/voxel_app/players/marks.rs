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

    /// 导出方位指示条所需的服务端规则开关与同维其他玩家采样（含潜行与隐匿标志）。
    pub(in crate::voxel_app) fn locator_samples(
        &self,
    ) -> (bool, Vec<mw_ui::locator_bar::LocatorSample>) {
        let hidden = &self.locator.hidden;
        let samples = self
            .visible
            .iter()
            .map(|(&id, t)| {
                let wearing_head = self
                    .armor
                    .get(&id)
                    .and_then(|slots| slots[0].as_deref())
                    .is_some_and(mw_ui::locator_bar::is_concealing_head_item);
                let concealed = wearing_head || hidden.binary_search(&id).is_ok();
                mw_ui::locator_bar::LocatorSample {
                    id,
                    pos: t.current.feet,
                    crouching: t.current.crouching,
                    concealed,
                }
            })
            .collect();
        (self.locator.enabled, samples)
    }
}
