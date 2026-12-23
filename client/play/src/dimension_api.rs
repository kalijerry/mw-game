//! 宿主上的维度入口：查询活动维度、登记并切换维度实例。

use crate::dimension_records::PlayerDims;
use crate::dimension_save::{full_table, write_records};
use crate::game::VoxelGame;
use mw_save::ChunkStore;
use mw_worldgen::dimension::{DimensionDef, DimensionId};

/// 主维度的磁盘名。侧车文件在主维度沿用旧名，其余维度多一段它。
pub fn main_dimension_slug() -> String {
    DimensionId::main().file_slug()
}

impl VoxelGame {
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

    /// 维度表：主维度在前，额外维度按创建顺序。出生点是方块坐标。
    pub fn dimensions(&self) -> Vec<DimensionDef> {
        let feet = self.admin.spawn;
        let spawn = [feet.x.floor(), feet.y.floor() - 1., feet.z.floor()].map(|v| v as i64);
        full_table(&self.generator, Some(spawn), self.dims.defs())
    }

    /// 按 `def` 新建一个额外维度并登记进维度表：生成器按 `def.pin` 与由世界种子、维度标识派生的
    /// 种子创建，玩法包按本局的配方造全新一份，模拟追到当前全局时钟，停放待切换。
    /// 有存档目录时，声明和维度表在同一次提交里原子写进清单；失败时不登记。
    pub fn create_dimension(&mut self, def: DimensionDef) -> Result<(), String> {
        if self.dims.contains(&def.id) {
            return Err(format!("维度已存在：{}", def.id.as_str()));
        }
        let maker = self.dims.maker().ok_or("这一局没有造维度的材料")?;
        let mut inst = maker.build(&self.registry, self.saving.as_ref(), &def)?;
        self.apply_gravity_to_instance(def.id.as_str(), &mut inst);
        if let Some(s) = self.saving.as_ref() {
            if !s.supports_dimensions() {
                return Err("存档还是旧布局，不能容纳额外维度，请先升级存档".into());
            }
            s.declare_dimension(&def.id.file_slug())?;
            let mut extra = self.dims.defs().to_vec();
            extra.push(def.clone());
            let pin = self.generator.clone();
            let active = self.dims.active().clone();
            let tail = PlayerDims {
                respawn: &self.life.respawn_dim,
                last: &self.dims.travel.last,
            };
            s.with_store(|st| {
                st.begin_batch();
                let wrote = write_records(st, &pin, &extra, &active, &tail)
                    .and_then(|()| st.flush().map_err(|e| e.to_string()))
                    .and_then(|()| st.barrier().map_err(|e| e.to_string()));
                if wrote.is_err() {
                    st.abort_batch();
                }
                wrote
            })?;
        }
        self.dims.register(def, inst)?;
        self.catch_up_parked(None);
        Ok(())
    }

    /// 把活动维度切到 `id`：地形流、玩法状态、流体、下落与生物整体交换，
    /// 原活动维度原样停放。玩家、背包、注册表、时钟与存档目录不动。
    /// 切换前所有停放维度先追平全局时钟，不足一毫秒的余量随活动实例交接，切换不改变时间。
    pub fn switch_dimension(&mut self, id: &DimensionId) -> Result<(), String> {
        if id == self.dims.active() {
            return Ok(());
        }
        if !self.dims.contains(id) {
            return Err(format!("没有这个维度：{}", id.as_str()));
        }
        self.catch_up_parked(None);
        let remainder = self.dim.simulation.remainder_ns();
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
        self.dim.simulation.set_remainder_ns(remainder);
        for (_, parked) in self.dims.parked_mut() {
            parked.simulation.set_remainder_ns(0);
        }
        Ok(())
    }
}
