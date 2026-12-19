//! 会话的立刻存档、自动存档推进与诊断提示汇总：区块、玩家位置及各持有者状态域。

use crate::game::VoxelGame;
use mw_save::{save_all, EnvironmentSave};
use mw_world::{Chunk, ChunkPos};

impl VoxelGame {
    /// 由宿主接管自动存档：到期时 `FrameOutput::autosave_due` 为真，不再由本包单独写盘，
    /// 避免世界与玩家背包、生命、饮食、路标不同步。
    pub fn set_manual_autosave(&mut self, on: bool) {
        self.manual_autosave = on;
    }

    /// 取出待展示的提示与新增的损坏存档告警（坏域、坏区域等）。
    pub fn take_notices(&mut self) -> Vec<String> {
        let mut out = std::mem::take(&mut self.life.pending_notices);
        if let Some(s) = self.saving.as_mut() {
            out.extend(s.take_new_problems());
        }
        out
    }

    /// 当前启用的运行时模块与已挂载玩法包标识列表（已排序，不含已停用模块）。
    pub fn enabled_modules(&self) -> Vec<String> {
        let mut modules = self.simulation.enabled_modules();
        for pack in &self.simulation.state().packs {
            let id = pack.id().to_owned();
            if !modules.contains(&id) {
                modules.push(id);
            }
        }
        modules.sort();
        modules
    }

    /// 单帧末的卸载区块落盘、坏域/坏区域告警采集与自动存档检查。
    pub(crate) fn tick_saving(
        &mut self,
        evicted: Vec<(ChunkPos, Chunk)>,
        dt: f32,
        notices: &mut Vec<String>,
    ) -> bool {
        if let Some(s) = self.saving.as_mut() {
            if let Err(e) = s.evicted(evicted) {
                let msg = format!("卸载区块写盘失败：{e}");
                eprintln!("{msg}");
                notices.push(msg);
            }
            for problem in s.take_new_problems() {
                let msg = format!("存档损坏已隔离：{problem}");
                eprintln!("{msg}");
                notices.push(msg);
            }
        }
        let mut autosave_due = false;
        if self.saving.as_mut().is_some_and(|s| s.due(dt)) {
            if self.manual_autosave {
                autosave_due = true;
            } else if let Err(e) = self.save() {
                let msg = format!("自动存档失败：{e}");
                eprintln!("{msg}");
                notices.push(msg);
            }
        }
        autosave_due
    }

    /// 立刻存档：改过的区块、玩家位置、元数据。没有存档目录时什么也不做。
    pub fn save(&mut self) -> Result<(), String> {
        let modified = self.streamer.take_modified();
        let feet = self.player.body.pos;
        let respawn = self.life.respawn;
        let respawn_bed = self.life.respawn_bed;
        let env_save = EnvironmentSave(self.env.env.clone());
        match self.saving.as_mut() {
            Some(s) => s.save(modified, feet, respawn, respawn_bed, |store| {
                let mut problems = self.simulation.save(store);
                for (domain, err) in save_all(store, &[&env_save]) {
                    problems.push(format!("{domain}：{err}"));
                }
                if let Err(e) = self.actors.save(store) {
                    problems.push(format!("{}：{e}", crate::actors_save::ACTORS_DOMAIN));
                }
                problems
            }),
            None => Ok(()),
        }
    }
}
