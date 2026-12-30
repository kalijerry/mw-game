//! 容器宿主的存档：取快照、收回分页账本和脏标记。

use super::ChestHost;
use anyhow::Result;
use mw_save::paged::PageLedger;
use mw_save::StateStore;

impl ChestHost {
    /// 在世界批次内预写。没有改动不写；返回要在批次成功后登记的修订。
    pub(in crate::authority) fn stage_save(
        &mut self,
        store: &mut dyn StateStore,
    ) -> Result<Option<u64>> {
        let Some((rev, deferred)) = self.stage_save_deferred() else {
            return Ok(None);
        };
        let pages = deferred.write(store)?;
        self.restore_pages(pages);
        Ok(Some(rev))
    }

    /// 采集容器快照并交出页账本，供后台线程编码与分页写入。
    pub(in crate::authority) fn stage_save_deferred(
        &mut self,
    ) -> Option<(u64, crate::authority::boundary_bg::DeferredChests)> {
        if self.rev == self.saved && !self.sim.dirty && !self.jukebox.dirty {
            return None;
        }
        let deferred = crate::authority::boundary_bg::DeferredChests {
            containers: self.containers.clone(),
            kinds: self.encode_kinds(),
            furnace_xp: self.encode_furnace_xp(),
            jukebox: self.jukebox.take_save(),
            rev: self.rev,
            pages: std::mem::take(&mut self.pages),
        };
        // 写盘期间的补算会重新标上，所以在取状态时清，不等写完。
        self.sim.dirty = false;
        Some((self.rev, deferred))
    }

    /// 后台存档成功后收回容器分页账本。
    pub(in crate::authority) fn restore_pages(&mut self, pages: PageLedger) {
        self.pages = pages;
    }

    /// 工厂线改过箱子内容（不经差量、不改域修订）：下次存档要写出。
    pub(in crate::authority) fn mark_external(&mut self) {
        self.sim.dirty = true;
    }

    /// 批次成功后登记已存修订。
    pub(in crate::authority) fn mark_saved(&mut self, rev: u64) {
        self.saved = rev;
    }

    /// 那一批没能提交：下次要写出。
    pub(in crate::authority) fn save_failed(&mut self) {
        self.sim.dirty = true;
    }
}
