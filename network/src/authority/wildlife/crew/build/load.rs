//! 从 `build` 拆出：`load`、`unload`、`land`。

use super::*;

impl Yard<'_> {
    /// 给一架空闲飞行机派货：先接手没人运的批次，没有再领新的。
    pub(in super::super) fn load(
        &mut self,
        build: &mut Build,
        carried: &[u64],
    ) -> Result<Option<Haul>, Stall> {
        let haul = |id, at: BlockPos| Haul {
            id,
            at: [at.x, at.y, at.z],
        };
        let batches = build.queue.batches(build.job);
        if let Some(b) = batches.iter().find(|b| !carried.contains(&b.id)) {
            return Ok(Some(haul(b.id, b.cells[0].0)));
        }
        let left = (!self.stock.free).then(|| {
            let mut left = Sources::find(self.st, self.player, self.stock.depot).stock();
            let held = batches.iter().flat_map(|b| &b.cells);
            for (item, n) in bill(self.st, held).unwrap_or_default() {
                left.entry(item)
                    .and_modify(|have| *have = have.saturating_sub(n));
            }
            left
        });
        let load = if self.stock.free { FREE_LOAD } else { LOAD };
        let mut reserve = Reserve { st: self.st, left };
        let view = self.view();
        let (batch, report) = build
            .queue
            .claim(build.job, &view, &mut reserve, SCAN, load);
        build.missing = match batch {
            Some(_) => Vec::new(),
            None => report.missing.keys().copied().collect(),
        };
        match batch {
            Some(b) => Ok(Some(haul(b.id, b.cells[0].0))),
            None if !build.missing.is_empty() => Err(Stall::NoMaterial),
            None => Ok(None),
        }
    }

    /// 一批运到现场：扣料和放下一起提交。料被人拿走了就一格也不放，整批回到队里。
    pub(in super::super) fn unload(&mut self, build: &mut Build, id: u64) {
        let batches = build.queue.batches(build.job);
        let Some(batch) = batches.iter().find(|b| b.id == id) else {
            return;
        };
        let view = self.view();
        let ready: Vec<_> = { batch.cells.iter() }
            .filter(|(at, want)| {
                let now = view.block(*at);
                now.is_some_and(|now| now != *want && view.replaceable(now))
                    && view.body_fits(*at, *want)
            })
            .copied()
            .collect();
        if let Err(e) = self.land(&ready) {
            self.error = Some(e);
        }
        let mut settled = Settled(self.view());
        build.queue.finish(build.job, id, &mut settled);
    }

    pub(super) fn land(&mut self, cells: &[(BlockPos, BlockId)]) -> Result<()> {
        if cells.is_empty() {
            return Ok(());
        }
        let mut drawn = Draw::default();
        if !self.stock.free {
            let sources = Sources::find(self.st, self.player, self.stock.depot);
            let taken = bill(self.st, cells).and_then(|want| sources.draw(self.st, &want));
            let Some(taken) = taken else {
                return Ok(());
            };
            drawn = taken;
        }
        let blocks = &*self.ground.blocks;
        let parts = cells.iter().flat_map(|&(p, b)| fills(blocks, p, b));
        let all = parts.chain(cells.iter().copied());
        let set: Vec<_> = all.map(|(p, b)| ([p.x, p.y, p.z], b)).collect();
        // 放下的是箱子就同时建好空容器。
        self.st
            .chests
            .create_placed(&self.st.catalog.block_table, &set, &mut drawn.boxes)?;
        let (edits, net) = (group(&set), drawn.net.as_ref());
        self.st.land_bulk_drawing(&edits, drawn.boxes, net)?;
        Ok(())
    }
}
