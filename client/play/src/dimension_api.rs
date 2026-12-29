//! 宿主上的维度入口：查询活动维度、登记并切换维度实例。

use crate::game::VoxelGame;
use mw_worldgen::dimension::DimensionId;

/// 主维度的磁盘名。侧车文件在主维度沿用旧名，其余维度多一段它。
pub fn main_dimension_slug() -> String {
    DimensionId::main().file_slug()
}

impl VoxelGame {
    /// 全局游戏时钟：活动实例的模拟时刻，毫秒。
    pub fn global_time_ms(&self) -> u64 {
        self.dim.simulation.now_ms()
    }

    /// 唱片机与空间音乐用的游戏时钟（毫秒）：联机/远端模式优先取服务端时钟，
    /// 与 `deck_vehicle_now_ms` 一致，避免 `remote_step` 下本地模拟钟停在 0。
    pub fn music_now_ms(&self) -> u64 {
        if self.remote_life.is_some() {
            self.remote_space_ms()
        } else {
            self.dim.simulation.now_ms()
        }
    }

    /// 当前活动维度。单维度存档恒为主维度。
    pub fn active_dimension(&self) -> &DimensionId {
        self.dims.active()
    }

    /// 当前活动维度的磁盘名（`FileSlug`），供按维度分文件的侧车数据（地图缓存、路标）取名。
    pub fn active_dimension_slug(&self) -> String {
        self.dims.active().file_slug()
    }

    /// 全部已载入的维度，按标识排序。
    pub fn dimension_ids(&self) -> Vec<DimensionId> {
        self.dims.ids()
    }

    /// 把活动维度切到 `id`：地形流、玩法状态、流体、下落与生物整体交换，
    /// 原活动维度原样停放。玩家、背包、注册表、时钟与存档目录不动。
    pub fn switch_dimension(&mut self, id: &DimensionId) -> Result<(), String> {
        if id == self.dims.active() {
            return Ok(());
        }
        if !self.dims.contains(id) {
            return Err(format!("没有这个维度：{}", id.as_str()));
        }
        // 旧实例在渲染器上的网格撤下，新实例的区块重新出网格；未完成的传送与落点搜索作废。
        let stale = self.dim.streamer.withdraw_meshes();
        let spaces = self.dim.spaces.withdraw();
        let leaves = self.dim.streamer.bushy_radius();
        let cover = self.dim.streamer.cover_rings();
        self.dims.switch_to(id, &mut self.dim)?;
        self.sync_active_gravity();
        let now = self.dim.simulation.now_ms();
        self.sync_load_tickets(now);
        self.dim.streamer.set_bushy(leaves);
        self.dim.streamer.set_cover(cover);
        self.dims.travel.stale.extend(stale);
        self.dims.travel.stale_spaces.extend(spaces);
        self.dim.streamer.remesh_all();
        self.admin.pending = None;
        self.drop_selection();
        self.dims.travel.search = None;
        Ok(())
    }
}
