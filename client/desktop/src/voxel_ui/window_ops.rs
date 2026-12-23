//! 当前窗口属于哪一种；格子操作的翻译在 `mw-net-glue`，和对照测试共用。

pub use mw_net_glue::{translate, translate_each, Window};

impl super::VoxelUi {
    /// 打开着的箱子或熔炉窗口对应的方块坐标。
    pub(super) fn container_pos(&self) -> Option<mw_world::BlockPos> {
        self.chest
            .or(self.furnace)
            .filter(|_| self.ui.machine_open())
    }

    /// 当前窗口的种类，翻译格子操作时用。箱子窗口开着就按箱子窗口算。
    pub fn window(&self) -> Window {
        #[cfg(feature = "factory")]
        if self.open_machine_pos().is_some() {
            return Window::Machine;
        }
        match self.container_pos() {
            Some(pos) if self.chest.is_none() => Window::Furnace([pos.x, pos.y, pos.z]),
            Some(pos) => Window::Container([pos.x, pos.y, pos.z]),
            None => Window::Inventory,
        }
    }
}
