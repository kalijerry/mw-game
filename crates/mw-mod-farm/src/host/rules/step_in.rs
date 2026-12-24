//! 从 `rules` 拆出：`step_in`、`refresh`。

use super::*;

impl FarmHost {
    /// 仅推进满足 `active` 的区块里的耕地与树苗；范围外保留进度与脏标记，重新进入后继续推进。
    pub fn step_in(
        &mut self,
        grid: &dyn Grid,
        env: Env<'_>,
        events: &[WorldEvent],
        time: Interval,
        active: &dyn Fn(ChunkPos) -> bool,
    ) -> Stepped {
        let changes = water_changes(grid, events, &mut self.book.dirty);
        if time.to == time.from && self.book.dirty.is_empty() {
            return Stepped::default();
        }
        let dt_ms = time.to.saturating_sub(time.from);
        self.site.refresh_env(env.seed, env.weather, env.view);
        let before: BTreeMap<Pos, u8> = self.farm.stages().into_iter().collect();
        let mut synced = BTreeSet::new();
        for &pos in before.keys() {
            let at = block_of(pos);
            if !active(at.chunk()) {
                continue;
            }
            let refresh = source_changed(at, &self.book.dirty);
            let wanted = time.to > time.from || refresh;
            let changes = refresh.then_some(&changes);
            if wanted && self.book.sample(grid, &self.site, at, time, changes) && refresh {
                synced.insert(pos);
            }
            let crop_pos = at.offset([0, 1, 0]);
            if wanted && grid.chunk(crop_pos.chunk()).is_some() {
                self.site.set_lit(at, self.crop_lit(grid, env, crop_pos));
            }
        }
        self.farm
            .advance_in(time.to, dt_ms, &|p| active(block_of(p).chunk()));
        self.site.settle();
        let born: Vec<_> = self
            .farm
            .stages()
            .into_iter()
            .filter(|(pos, _)| !before.contains_key(pos))
            .map(|(pos, _)| block_of(pos).chunk())
            .collect();
        let sync = self
            .farm
            .stages()
            .into_iter()
            .filter(|(pos, stage)| synced.contains(pos) || before.get(pos) != Some(stage))
            .map(|(pos, stage)| (block_of(pos), self.shown_stage(pos, stage)))
            .collect();
        self.book.dirty.retain(|&c| !active(c));
        // 空架上刚长出的后代还没采过水源和光照，下一步补采。
        self.book.dirty.extend(born);
        self.saplings.defer_inactive(dt_ms, |p| active(p.chunk()));
        let grow = self.saplings.step_all_in(
            time.to,
            env.seed,
            grid,
            |p| active(p.chunk()),
            |p| {
                is_raining_at(env, p, time.to)
                    || has_adjacent_water(grid, p)
                    || has_adjacent_water(grid, p.offset([0, -1, 0]))
            },
        );
        let wild_grow = self.wild_plants.due_positions(time.to, |p| {
            active(p.chunk()) && grid.chunk(p.chunk()).is_some()
        });
        Stepped {
            ran: true,
            sync,
            grow,
            wild_grow,
        }
    }

    /// 交互前把该格追到此刻：以空变更重采水源与光照，再推进模块。返回 `(就绪, 该格已开始的阶段)`。
    pub fn refresh(
        &mut self,
        grid: &dyn Grid,
        env: Env<'_>,
        pos: BlockPos,
        now: u64,
    ) -> (bool, Option<u8>) {
        let time = Interval { from: now, to: now };
        self.site.refresh_env(env.seed, env.weather, env.view);
        let ready = self
            .book
            .sample(grid, &self.site, pos, time, Some(&WaterChanges::new()));
        let crop_pos = pos.offset([0, 1, 0]);
        if grid.chunk(crop_pos.chunk()).is_some() {
            self.site.set_lit(pos, self.crop_lit(grid, env, crop_pos));
        }
        self.farm.advance(now);
        self.site.settle();
        let stage = ready
            .then(|| {
                let stage = self.cell(pos).filter(|c| c.state.is_some())?.stage;
                Some(self.shown_stage(pos_of(pos), stage))
            })
            .flatten();
        (ready, stage)
    }
}
