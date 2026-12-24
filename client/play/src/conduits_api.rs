//! 游戏会话对外的事件筛选与管线标签入口。

#[cfg(feature = "factory")]
use crate::conduits::Conduits;
#[cfg(feature = "factory")]
use crate::game::VoxelGame;

#[cfg(feature = "factory")]
impl VoxelGame {
    /// 管线标签、标签外观与手持打标器。工厂未启用时返回 `None`。
    #[cfg(feature = "factory")]
    pub fn conduits(&self) -> Option<&Conduits> {
        Some(&self.dim.simulation.state().factory.as_ref()?.conduits)
    }
}
