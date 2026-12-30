//! 从 `mount` 拆出：`ensure_resident_many`、`resident_limit_for_test`、`resident_limit` 等。

use super::*;

impl AuthorityState {
    /// 同 [`Self::ensure_resident`]，一批区块共用一次存档打开。返回成功登记的个数，
    /// 读不出的区块只记一行，不挡其余的。
    pub(in crate::authority) fn ensure_resident_many(
        &mut self,
        list: &[ChunkPos],
    ) -> Result<usize> {
        self.install_many(list, None)
    }

    /// 同上，但这一批先不受常驻上限约束，一块也不淘汰。整批挂载完再统一刷新一次发布。
    /// 调用方读完这批后要调 [`Self::trim_resident`] 收回上限。
    pub(in crate::authority) fn ensure_resident_over(
        &mut self,
        list: &[ChunkPos],
    ) -> Result<usize> {
        let loader = self
            .route
            .loaders
            .get(&self.route.cur_dim)
            .cloned()
            .ok_or_else(|| {
                anyhow!(
                    "no chunk source for dimension {}",
                    self.route.cur_dim.as_str()
                )
            })?;
        let (existing, mut loaded) = (self.publications.read().unwrap(), 0);
        let mut seen = BTreeSet::new();
        let mut pending = Vec::with_capacity(list.len());
        for &pos in list {
            if !seen.insert(pos) {
                continue;
            }
            if existing.contains_key(&pos) {
                loaded += 1;
            } else {
                pending.push(pos);
            }
        }
        drop(existing);
        if pending.is_empty() {
            return Ok(loaded);
        }
        let mut store = loader.open_store()?;
        let mut added = Vec::with_capacity(pending.len());
        for pos in pending {
            match loader.load_in(&mut store, pos) {
                Ok(chunk) => {
                    self.update_resident(pos, Some(chunk))?;
                    self.resident.insert(pos);
                    self.publish_dirty.insert(pos);
                    added.push(pos);
                }
                Err(e) if e.downcast_ref::<mw_save::SaveError>().is_some() => {
                    let dim = self.route.cur_dim.clone();
                    self.report_unreadable_chunk(&dim, pos, &format!("{e:#}"), &[]);
                }
                Err(e) => eprintln!("mw-network: 区块 {pos:?} 没能登记为常驻：{e}"),
            }
        }
        if !added.is_empty() {
            // 新驻留块中的静止掉落也必须首帧出现。
            let prev_drops_rev = self.last_drops_rev;
            self.last_drops_rev = self.world.revision(DROPS_ID).unwrap_or(0).wrapping_sub(1);
            if let Err(e) = refresh_publications(self) {
                for pos in added {
                    let _ = self.update_resident(pos, None);
                    self.resident.remove(&pos);
                    self.publish_dirty.remove(&pos);
                }
                self.last_drops_rev = prev_drops_rev;
                return Err(e);
            }
            let now = self.dim.world.now_ms();
            for pos in added {
                if self.is_chunk_active(pos) {
                    self.dim.last_in_window.insert(pos, now);
                    self.wildlife.load(pos);
                }
                loaded += 1;
            }
        }
        Ok(loaded)
    }

    /// 超出常驻上限的部分现在就淘汰掉；剩下的都不能丢时停手。
    pub(in crate::authority) fn trim_resident(&mut self, incoming: ChunkPos) -> Result<()> {
        let centers = self.active_centers();
        let limit = self.resident_limit(&centers);
        while self.resident.len() > limit {
            let Some(old) = self.evict_candidate(&centers, incoming) else {
                break;
            };
            self.evict(old)?;
        }
        Ok(())
    }

    fn install_many(&mut self, list: &[ChunkPos], limit: Option<usize>) -> Result<usize> {
        let loader = self
            .route
            .loaders
            .get(&self.route.cur_dim)
            .cloned()
            .ok_or_else(|| {
                anyhow!(
                    "no chunk source for dimension {}",
                    self.route.cur_dim.as_str()
                )
            })?;
        let mut store = loader.open_store()?;
        let mut loaded = 0;
        for pos in list {
            if self.publications.read().unwrap().contains_key(pos) {
                loaded += 1;
                continue;
            }
            match loader
                .load_in(&mut store, *pos)
                .and_then(|chunk| match limit {
                    Some(limit) => {
                        let centers = self.active_centers();
                        self.install_with_limit(*pos, chunk, limit, &centers)
                    }
                    None => self.install(*pos, chunk),
                }) {
                Ok(()) => loaded += 1,
                Err(e) if e.downcast_ref::<mw_save::SaveError>().is_some() => {
                    let dim = self.route.cur_dim.clone();
                    self.report_unreadable_chunk(&dim, *pos, &format!("{e:#}"), &[]);
                }
                Err(e) => eprintln!("mw-network: 区块 {pos:?} 没能登记为常驻：{e}"),
            }
        }
        Ok(loaded)
    }

    #[cfg(test)]
    pub(in super::super) fn resident_limit_for_test(&self, centers: &[ChunkPos]) -> usize {
        self.resident_limit(centers)
    }

    pub(super) fn resident_limit(&self, centers: &[ChunkPos]) -> usize {
        // 布景先整片载入再一次落地，中途淘汰了还没改过的块，整批写入会被拒收。
        // 有玩家在场时他的视野已经占掉大半上限，大厂区必然撞上。
        if self.server.srv_world.staging {
            return usize::MAX;
        }
        let ordinary = self.ordinary_resident_limit(centers);
        ordinary
            + self
                .craft_held_count()
                .min(MAX_RESIDENT_HARD.saturating_sub(ordinary))
    }

    /// 只扣除必须常驻的加载票和工地，多个玩家的视野可能互相重叠。
    /// 安装时由 resident_limit 按真实驻留量执行总上限，不提前扣掉理论视野。
    pub(in crate::authority) fn craft_chunk_budget(&self) -> usize {
        let held = self.load_tickets.world_chunk_count() + self.crew_held_count();
        MAX_RESIDENT_HARD.saturating_sub(held)
    }

    fn ordinary_resident_limit(&self, centers: &[ChunkPos]) -> usize {
        let active = centers.len().max(self.presence.len());
        // 每人一整个开放范围：少于这个数时范围内的块全在用，走满后远处只会回“忙”。
        let window = |view: [u8; 2]| {
            let [h, v] = view.map(|r| 2 * usize::from(r) + 1);
            h * h * v
        };
        let held = self.load_tickets.world_chunk_count() + self.crew_held_count();
        // 本机房主可以看得比别人远，硬上限至少装得下他一个人的范围。
        let owner = window(self.grants.view_of(OWNER));
        let others = window(self.grants.view_radius()).saturating_mul(active.saturating_sub(1));
        BASE_RESIDENT
            .max(owner.saturating_add(others).saturating_add(held))
            .min(MAX_RESIDENT_HARD.max(owner + held))
    }

    pub(super) fn install(&mut self, pos: ChunkPos, chunk: Chunk) -> Result<()> {
        let centers = self.active_centers();
        let limit = self.resident_limit(&centers);
        self.install_with_limit(pos, chunk, limit, &centers)
    }

    pub(in crate::authority) fn install_with_limit(
        &mut self,
        pos: ChunkPos,
        chunk: Chunk,
        limit: usize,
        centers: &[ChunkPos],
    ) -> Result<()> {
        if self.publications.read().unwrap().contains_key(&pos) {
            if self.is_chunk_active(pos) {
                self.dim.last_in_window.insert(pos, self.dim.world.now_ms());
                self.wildlife.load(pos);
            }
            return Ok(());
        }
        if self.resident.len() >= limit {
            let old = self
                .evict_candidate(centers, pos)
                .ok_or(RequestError::Busy)?;
            self.evict(old)?;
        }
        // 视距调小后超出的部分分摊到后面几次收块里收掉，不在一拍里全收。
        for _ in 0..SHRINK_STEP {
            if self.resident.len() < limit {
                break;
            }
            match self.evict_candidate(centers, pos) {
                Some(old) if !self.is_chunk_active(old) => self.evict(old)?,
                _ => break,
            }
        }
        self.update_resident(pos, Some(chunk))?;
        self.resident.insert(pos);
        self.publish_dirty.insert(pos);
        // 新驻留块中的静止掉落也必须首帧出现。
        self.last_drops_rev = self.world.revision(DROPS_ID).unwrap_or(0).wrapping_sub(1);
        if let Err(e) = refresh_publications(self) {
            self.update_resident(pos, None)?;
            self.resident.remove(&pos);
            self.publish_dirty.remove(&pos);
            return Err(e);
        }
        if self.is_chunk_active(pos) {
            self.dim.last_in_window.insert(pos, self.dim.world.now_ms());
            self.wildlife.load(pos);
        }
        Ok(())
    }

    pub(in super::super) fn update_resident(
        &mut self,
        p: ChunkPos,
        chunk: Option<Chunk>,
    ) -> Result<()> {
        let payload = crate::authority::terrain::mount::encode(p, chunk.as_ref());
        self.world
            .install_host_result(TERRAIN_ID, payload)
            .map_err(|e| anyhow!("terrain mount: {e:?}"))?;
        Ok(())
    }
}
