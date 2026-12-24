//! 游戏会话对外的事件筛选与管线标签入口。

#[cfg(feature = "factory")]
use crate::conduits::{Conduits, LabelerAction};
#[cfg(feature = "factory")]
use crate::game::VoxelGame;
#[cfg(feature = "factory")]
use mw_logistics::tag_look::{LookError, TagLook};

#[cfg(feature = "factory")]
impl VoxelGame {
    /// 管线标签、标签外观与手持打标器。工厂未启用时返回 `None`。
    #[cfg(feature = "factory")]
    pub fn conduits(&self) -> Option<&Conduits> {
        Some(&self.dim.simulation.state().factory.as_ref()?.conduits)
    }

    /// 手持打标器：按选择器给出的外观与标签，对世界里的管线打标。工厂未启用时返回 `None`。
    #[cfg(feature = "factory")]
    pub fn label(
        &mut self,
        tag: u16,
        look: TagLook,
        action: &LabelerAction,
    ) -> Option<Result<usize, LookError>> {
        let factory = self
            .dim
            .simulation
            .edit(mw_mod_logistics::LOGISTICS_ID)?
            .factory
            .as_mut()?;
        Some(
            factory
                .conduits
                .apply_choice(self.dim.streamer.world(), tag, look, action),
        )
    }
}
