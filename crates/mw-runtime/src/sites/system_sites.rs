//! 从 `sites` 拆出：`system_sites`。

use super::*;

impl<S: Site> System for Sites<S> {
    type Snapshot = SiteViews<S::View>;
    fn name(&self) -> &'static str {
        S::ID
    }
    fn version(&self) -> u32 {
        S::VERSION
    }
    fn reads(&self) -> &[&'static str] {
        self.reads
    }
    fn first_wake(&self) -> Wake {
        self.wake()
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let resumed = std::mem::take(&mut self.resumed);
        let hot = ctx.hot();
        match &mut self.storage {
            Storage::Bucketed(b) => {
                shard::tick_bucketed(ctx, b, &mut self.views, self.seed, resumed, now);
                return b.wake();
            }
            Storage::Flat { cells, queue } => {
                let (grid, mut batch, mut due_n) = (
                    RegionGrid::new(RegionGrid::DEFAULT_SHIFT),
                    hot.batch(),
                    0u64,
                );
                while let Some(&(due, p)) = queue.first() {
                    if due > now {
                        break;
                    }
                    // 恢复后逾期的预约只按当前时刻结算一次，不逐个补跑历史周期。
                    let t = if resumed && due < now { now } else { due };
                    queue.pop_first();
                    let row = cells.get_mut(&p).expect("队列只包含已安装的站点");
                    let clock = hot.site_clock();
                    let changed = self
                        .sample
                        .as_mut()
                        .is_some_and(|(_, sample)| sample(&mut row.state, ctx));
                    let advanced = row.state.advance(row.at, t, self.seed);
                    batch.site(clock, S::ID, grid, p);
                    due_n += 1;
                    if advanced || changed {
                        self.views.settled(t, p, Arc::new(row.state.view()));
                        ctx.changed();
                    }
                    row.schedule(t);
                    if let Some(next) = row.due {
                        queue.insert((next, p));
                    }
                }
                hot.flush(batch);
                ctx.add_work(due_n);
                SitesChanged::emit(ctx, S::ID, self.views.take_changes());
            }
        }
        self.wake()
    }
    fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        self.run_command(None, now, bytes)
    }
    fn command_as(&mut self, player: u64, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        self.run_command(Some(player), now, bytes)
    }
    fn snapshot(&self) -> Self::Snapshot {
        self.views.snapshot()
    }
    fn refresh_snapshot(&mut self, previous: &mut Self::Snapshot) {
        self.views.refresh(previous);
    }
    fn upstream_replaced(&mut self) {
        if let Some((make, sample)) = &mut self.sample {
            *sample = make();
        }
    }
    fn save(&self) -> Vec<u8> {
        self.storage.save()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != S::VERSION {
            return Err("站点版本不匹配".into());
        }
        let mut r = Reader::new(bytes);
        let mut out = Self {
            reads: self.reads,
            sample: self.sample.as_ref().map(|&(make, _)| (make, make())),
            seed: self.seed,
            storage: self.storage.empty_like(),
            views: Views::new(),
            resumed: true,
        };
        for _ in 0..r.u32()? {
            let p = BlockPos::from_array(r.coords()?);
            if out.storage.contains_key(&p) {
                return Err("存档重复占用同一位置".into());
            }
            let at = r.u64()?;
            let state = S::decode(r.bytes()?)?;
            out.install(
                p,
                Entry {
                    state,
                    at,
                    due: None,
                },
            );
        }
        if !r.is_empty() {
            return Err("站点存档尾部有多余数据".into());
        }
        out.views.settle();
        Ok(out)
    }
}
