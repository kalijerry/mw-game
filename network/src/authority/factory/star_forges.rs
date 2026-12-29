//! 从 `factory` 拆出：`star_forges`、`state`、`clock_ms` 等。

use super::*;

impl FactoryHost {
    /// 熔星炉控制器（位置、朝向、是否成形），和结构的变化次数；后者没变时前者也没变。
    pub(in super::super) fn star_forges(
        &self,
    ) -> (
        u64,
        impl Iterator<Item = (BlockPos, mw_forge_ring::Facing, bool)> + '_,
    ) {
        let structures = &self.state.structures;
        let list = structures.tracked_of(mw_forge_ring::STAR_FORGE_ID);
        (structures.changes(), list)
    }

    /// 工厂状态，只读。
    pub(in super::super) fn state(&self) -> &mw_factory_host::FactoryState {
        &self.state
    }

    /// 工厂时钟（游戏毫秒）。
    pub(in super::super) fn clock_ms(&self) -> u64 {
        self.last_ms
    }

    /// 同 [`Self::step`]，物品管借用服务端的箱子：推进前刷新箱子内容，推进后写回变化的格子。
    /// 返回是否改过服务端箱子；放不下的货物排进落地队列。
    pub(in super::super) fn step_chests(
        &mut self,
        snap: &TerrainSnapshot,
        revs: &BTreeMap<[Coord; 3], u64>,
        now_ms: u64,
        server: &mut mw_mod_containers::Containers,
    ) -> Result<bool> {
        self.bind_locks(&server.locks);
        let mut changed = self.sync_world_with(snap, revs, server);
        let mut remaining = now_ms.saturating_sub(self.last_ms);
        // 同一份出货可能已有后续的漏斗扣货日志。每拍只让库网看到当时的库存。
        // 补算只覆盖库网保留的拍数和末尾不足一拍的一段，不按停服时长逐刻循环。
        loop {
            let (dt, port_dt) = self.vault_port_step(remaining);
            self.last_ms += dt;
            changed |= self.advance_chests(dt, port_dt, server)?;
            remaining -= dt;
            if remaining == 0 {
                return Ok(changed);
            }
            // 导入口可能刚动过箱子，让下一段物品管看到实际余量。
            changed |= self.lend_chests(server, |_| ()).1;
        }
    }

    fn advance_chests(
        &mut self,
        dt: u64,
        port_dt: u64,
        server: &mut mw_mod_containers::Containers,
    ) -> Result<bool> {
        self.state
            .advance(dt)
            .map_err(|e| anyhow!("factory advance {e}"))?;
        self.state.craft_sites(&self.mirror, &mut self.containers);
        self.furnaces.refresh(server);
        self.state
            .tick_controllers(&self.mirror, &mut self.containers);
        let cooked = self.furnaces.write_back(server);
        self.tick_vault(dt);
        let back = self
            .sync_chests
            .write_back(&self.containers, &mut chest_source::ServerChests(server));
        for (pos, item, count) in back.overflow {
            self.queue_return(pos, item, count);
        }
        // 在箱子写回之后搬，免得被工厂的旧内容盖掉。
        let moved = self.tick_vault_ports(port_dt, server);
        Ok(back.touched || cooked || moved)
    }

    /// 宿主每刻调用：同步地形、喂事件、推进到服务端当前游戏时间。不借箱子，测试用。
    #[cfg(test)]
    pub(in super::super) fn step(
        &mut self,
        snap: &TerrainSnapshot,
        revs: &BTreeMap<[Coord; 3], u64>,
        now_ms: u64,
    ) -> Result<()> {
        self.sync_world(snap, revs);
        let dt = now_ms.saturating_sub(self.last_ms);
        // 工厂钟只前进：重放后可能领先世界钟，世界追上之前工厂不动。
        self.last_ms = self.last_ms.max(now_ms);
        self.state
            .advance(dt)
            .map_err(|e| anyhow!("factory advance {e}"))
    }

    /// 取走下一堆待落地的货物。
    #[cfg(test)]
    pub(in super::super) fn next_drop(&mut self) -> Option<([Coord; 3], String, u32)> {
        self.return_skip = self.return_skip.saturating_sub(1);
        self.pending.pop_front()
    }

    /// 写出全部工厂域，返回失败的域与原因。
    pub(in super::super) fn save(&mut self, store: &mut dyn StateStore) -> Result<()> {
        let deferred = self.save_deferred(store)?;
        let saved = deferred
            .write(store)
            .map_err(|errs| anyhow!("工厂状态没写成：{}", errs.join("、")))?;
        self.restore_block_pages(saved);
        Ok(())
    }

    /// 写出轻量工厂域与区块清单，并采集机器/电力快照供后台线程编码落盘。
    pub(in super::super) fn save_deferred(
        &mut self,
        store: &mut dyn StateStore,
    ) -> Result<mw_factory_host::DeferredBlocks> {
        let (mut failed, deferred) = self.state.save_domains_deferred(store);
        failed.extend(self.save_vault(store));
        domain::save_rev(self.rev, store)?;
        clock::save(self.last_ms, store)?;
        self.save_chunks(store)?;
        self.save_returns(store)?;
        if failed.is_empty() {
            Ok(deferred)
        } else {
            Err(anyhow!("工厂状态没写成：{}", failed.join("、")))
        }
    }

    /// 后台存档成功后收回机器与电力分页账本。
    pub(in super::super) fn restore_block_pages(
        &mut self,
        saved: mw_factory_host::SavedBlockPages,
    ) {
        self.state.restore_block_pages(saved);
    }
}
