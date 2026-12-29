//! 工厂域的服务端一侧：修订、日志部分、提交与存档域。
//!
//! 与容器域同一做法：窗口操作先在 `FactoryRead` 视图上核对出 [`FactoryStage`]，写交接日志
//! （[`Part`]），再 [`FactoryHost::commit`]。修订跟着存档同批写出，崩溃重放按它判断“已含 / 未含”。

use super::FactoryHost;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{split_qualified, AuthorityState};
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Context, Result};
use mw_coord::Coord;
use mw_factory_host::FactoryView;
use mw_mod_factory::{FactoryStage, FACTORY_ID};
use mw_runtime::action::Stage;
use mw_save::StateStore;
mod part;
pub(in crate::authority) use part::current_rev;
pub(in crate::authority) use part::redo;
pub(super) use part::site_button;

/// 工厂域修订的存档域名。
pub(in crate::authority) const FACTORY_REV_STATE: &str = "authority-factory-rev";

/// 读存档里的域修订：没有则为 0，长度不对拒绝开服。
pub(super) fn load_rev(store: &mut dyn StateStore) -> Result<u64> {
    match store.read_state(FACTORY_REV_STATE)? {
        Some(bytes) => {
            Ok(u64::from_le_bytes(bytes.as_slice().try_into().map_err(
                |_| anyhow!("{FACTORY_REV_STATE} 存档域长度不是 8 字节"),
            )?))
        }
        None => Ok(0),
    }
}

/// 把域修订写进当前批次。
pub(super) fn save_rev(rev: u64, store: &mut dyn StateStore) -> Result<()> {
    store.write_state(FACTORY_REV_STATE, &rev.to_le_bytes())?;
    Ok(())
}

impl FactoryHost {
    /// 刚提交的使用方块留下的提示编码；没有提示为 0。联机回执借 `placements` 位带给客户端。
    pub(in crate::authority) fn take_use_notice(&mut self) -> u64 {
        self.state
            .industry
            .take_notice()
            .map_or(0, mw_mod_factory::use_notice_code)
    }

    /// 刚提交的站点按钮被拒绝的原因。
    pub(in crate::authority) fn take_site_refusal(&mut self) -> Option<String> {
        self.state.take_site_refusal()
    }

    /// 工厂域修订。
    pub(in crate::authority) fn rev(&self) -> u64 {
        self.rev
    }

    /// 向世界级系统（团队研究之类）发命令，与单机走同一个站点宿主。
    pub(in crate::authority) fn system_command(
        &mut self,
        target: &str,
        player: u64,
        text: &str,
    ) -> Result<Vec<u8>, String> {
        let sites = self.state.sites.as_mut().ok_or("站点宿主未装配")?;
        sites.system_command(target, player, text)
    }

    /// 某坐标机器的窗口内容，带当前工厂域修订；那里没有机器为 `None`。
    #[cfg(test)]
    pub(in crate::authority) fn window(
        &self,
        pos: [Coord; 3],
    ) -> Option<mw_factory_host::MachineWindow> {
        self.state
            .machine_window(mw_world::BlockPos::new(pos[0], pos[1], pos[2]), self.rev)
    }

    /// 某坐标窗口内容的编码：机器窗口、管件设置窗口或储罐窗口；那里三者都不是为 `None`。
    #[cfg(test)]
    pub(in crate::authority) fn window_data(&self, pos: [Coord; 3]) -> Option<Vec<u8>> {
        self.window_for(pos, |_| true)
    }

    /// 这一格装着面件时，把面件设置附在窗口内容前面。
    pub(in crate::authority) fn with_covers(
        &self,
        pos: [Coord; 3],
        data: Option<Vec<u8>>,
    ) -> Option<Vec<u8>> {
        let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        self.state.with_covers(at, self.rev, data)
    }

    /// 某坐标机器给画面看的状态和节拍。
    pub(in crate::authority) fn sight(&self, pos: mw_world::BlockPos) -> mw_factory_host::Sight {
        self.state.sight(pos)
    }

    pub(in crate::authority) fn window_for(
        &self,
        pos: [Coord; 3],
        allowed: impl Fn([Coord; 3]) -> bool,
    ) -> Option<Vec<u8>> {
        let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        // 仓库操作台、缆绳锚点、合同台和工地台本身也是机器（管道靠这个进出货），玩家打开要看的是各自的页面。
        let desk = self.state.bay_view(at).is_some()
            || self.state.tether_view(at).is_some()
            || self.state.contract_view(at).is_some()
            || self.state.contract_site_view(at).is_some()
            || self.state.park_view(at).is_some();
        let desk = desk.then(|| self.plant_page(at)).flatten();
        if self.state.process.is_unformed_empty(at) {
            if let Some(plan) = self.state.structures.plan(at) {
                let sheet = mw_factory_host::PlanSheet::new(&plan);
                return Some(sheet.encode(|b| self.origin.block_name(b)));
            }
        }
        desk.map(|page| page.encode())
            .or_else(|| self.machine_page(at).map(|w| w.encode()))
            .or_else(|| self.state.pipe_window(at, self.rev).map(|w| w.encode()))
            .or_else(|| {
                let fault = self.state.pipe_fault_window(&self.mirror, at, self.rev);
                fault.map(|w| w.encode())
            })
            .or_else(|| {
                self.state
                    .tank_window_for(&self.mirror, at, self.rev, &allowed)
                    .map(|w| w.encode())
            })
            .or_else(|| Some(self.plant_page(at)?.encode()))
            .or_else(|| self.radio_page(at, &allowed))
            .or_else(|| self.power_page(at, &allowed))
            .or_else(|| Some(self.state.storage_card(at)?.encode()))
            .or_else(|| Some(self.state.line_card(at)?.encode()))
            .or_else(|| Some(self.state.quarry_card(at)?.encode()))
            .or_else(|| Some(self.state.probe_card(&self.mirror, at)?.encode()))
            .or_else(|| Some(self.state.cooling_card(at)?.encode()))
            .or_else(|| Some(self.state.grid_card(at)?.encode()))
            .or_else(|| Some(self.state.switch_card(at)?.encode()))
            .or_else(|| Some(self.works_page(at)?.encode()))
            .or_else(|| Some(self.endgame_page(at)?.encode()))
            .or_else(|| {
                let sites = self.state.sites.as_ref()?;
                let mut page = mw_packs::describe_site(sites.sim(), pos)?;
                page.add_stock(&self.state.site_tray(at));
                Some(page.encode())
            })
            .or_else(|| {
                let plan = self.state.structures.plan(at)?;
                let sheet = mw_factory_host::PlanSheet::new(&plan);
                Some(sheet.encode(|b| self.origin.block_name(b)))
            })
    }

    /// `at` 处控制器按图还缺的格子与该放的方块；不是没搭完的控制器返回 `None`。
    pub(in crate::authority) fn structure_gaps(
        &self,
        at: [Coord; 3],
    ) -> Option<Vec<(mw_world::BlockPos, mw_world::BlockId)>> {
        let at = mw_world::BlockPos::new(at[0], at[1], at[2]);
        let cells = self.state.structures.plan(at)?;
        let gaps = cells.iter().filter(|c| !c.ok);
        Some(
            gaps.filter_map(|c| Some((c.pos, *c.expected.first()?)))
                .collect(),
        )
    }

    pub(in crate::authority) fn is_frequency_chest(
        &self,
        world: &mw_runtime::World,
        pos: [Coord; 3],
    ) -> bool {
        use mw_mod_factory::FactoryRead;
        let p = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .and_then(|(_, s)| s.chunks.get(&p.chunk()))
            .is_some_and(|c| self.view().frequency_chest(c.get(p.local()).0))
    }

    pub(in crate::authority) fn reconcile_frequency_chunk(
        &mut self,
        world: &mw_runtime::World,
        pos: mw_world::ChunkPos,
    ) {
        self.state.reconcile_frequency_chunk(pos, || {
            world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?
                .1
                .chunks
                .get(&pos)
        });
    }

    pub(in crate::authority) fn close_frequency_window(&mut self, player: u64) {
        self.state.close_frequency_window(player);
    }

    pub(in crate::authority) fn frequency_data(
        &self,
        pos: [Coord; 3],
        player: u64,
        now: u64,
        hand: Option<mw_factory_host::frequency::Hand>,
    ) -> Option<Vec<u8>> {
        self.state
            .frequency_window(player, now, pos, hand)
            .map(|w| w.encode())
    }

    /// 管里与传送带、机械臂上所有在途货的画面位置。
    pub(in crate::authority) fn pipe_cargo(&self) -> Vec<mw_factory_host::CargoMark> {
        self.state.industry.pipe_cargo_marks()
    }

    /// 漏斗最近一个周期搬动过的货的画面位置（不计入在途库存）。
    pub(in crate::authority) fn hopper_cargo(&self) -> Vec<mw_factory_host::CargoMark> {
        self.state.industry.hopper_cargo_marks()
    }

    /// 现在有液体的流体管格。
    pub(in crate::authority) fn fluid_marks(&self) -> Vec<mw_factory_host::FluidMark> {
        self.state.fluid_marks()
    }

    pub(in crate::authority) fn line_running(&self, center: [Coord; 3]) -> bool {
        let at = mw_world::BlockPos::new(center[0], center[1], center[2]);
        self.state.industry.line_running(at)
    }

    /// 中心附近改过进出面的机器。
    pub(in crate::authority) fn face_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<mw_factory_host::FaceMark> {
        self.state.industry.face_marks(center, radius)
    }

    /// 一格管件现有的设置文本行，和窗口回显同一套。
    pub(in crate::authority) fn config_lines(&self, pos: mw_world::BlockPos) -> Vec<String> {
        self.state.industry.config_of(pos)
    }

    /// 核对用的只读视图。
    pub(in crate::authority) fn view(&self) -> FactoryView<'_> {
        FactoryView::new(&self.state, self.rev)
    }
}
