//! 从 `delta` 拆出：`read`。

use super::*;

impl ProductionCursor {
    /// 读取当前时刻的更新。可驻留窗口只检查每页的版本，按需投影变更页。
    /// 稀疏编号、开放写句柄、物品对不符或离开窗口时重发完整计数。
    /// 与全量读取相同，需要一致时刻时应暂停外部句柄的并发写入。
    pub fn read(
        &mut self,
        plant: &Plant,
        input: ItemId,
        output: ItemId,
        pool: &impl PageExecutor,
    ) -> ProductionDelta {
        if self.revision == u64::MAX {
            *self = Self {
                deferred: self.deferred,
                ..Self::default()
            };
        }
        let items = (input, output);
        let mut reset = self.items != Some(items) || plant.now < self.now;
        let mut changed = reset || self.now != plant.now;
        let resident = plant
            .resident
            .as_ref()
            .filter(|_| !plant.parallel.exposed());
        let clock_only =
            !reset && resident.is_some_and(|r| self.controls.as_ptr() == Arc::as_ptr(&r.controls));
        let payload = if clock_only {
            Payload::Clock
        } else if let Some(r) =
            resident.filter(|r| r.pages.iter().all(|p| p.same_items == Some(items)))
        {
            self.controls = Arc::downgrade(&r.controls);
            reset |= self.seen.len() != r.pages.len();
            self.plain = Buffers::default();
            self.seen.resize_with(r.pages.len(), Seen::default);
            let changes = if let Some(list) = Arc::get_mut(&mut self.changes) {
                list.clear();
                list
            } else {
                self.changes = Arc::default();
                Arc::get_mut(&mut self.changes).unwrap()
            };
            for (index, (page, seen)) in r.pages.iter().zip(&mut self.seen).enumerate() {
                let stamp = Arc::as_ptr(&page.stamp);
                if !reset && seen.stamp.as_ptr() == stamp && seen.revision == page.revision {
                    continue;
                }
                changes.push(seen.frames.vacant(|| Frame {
                    index,
                    at: plant.now,
                    models: if self.deferred {
                        Models::Deferred(page.snapshot())
                    } else {
                        Models::Ready(Vec::new())
                    },
                }));
            }
            let capture = |_: usize, batch: &mut [Arc<Frame>]| {
                for frame in batch {
                    let out = Arc::get_mut(frame).unwrap();
                    out.at = plant.now;
                    let page = &r.pages[out.index];
                    match &mut out.models {
                        Models::Ready(rows) => page.capture_models(r.elapsed, rows),
                        Models::Deferred(snapshot) => page.capture_clocks(r.elapsed, snapshot),
                    }
                }
            };
            if changes.len() < 8 {
                capture(0, changes);
            } else {
                pool.for_each(changes, 1, capture);
            }
            for frame in changes.iter() {
                let page = &r.pages[frame.index];
                let seen = &mut self.seen[frame.index];
                seen.stamp = Arc::downgrade(&page.stamp);
                seen.revision = page.revision;
                seen.frames.publish(frame);
            }
            reset |= changes.len() == r.pages.len();
            changed |= !changes.is_empty();
            Payload::Pages(self.changes.clone())
        } else {
            self.controls = Weak::new();
            self.seen.clear();
            if !self.changes.is_empty() {
                self.changes = Arc::default();
            }
            let mut rows = self.plain.vacant(Vec::new);
            plant.read_production_into(input, output, pool, Arc::get_mut(&mut rows).unwrap());
            changed = changed || self.plain.current.as_ref() != Some(&rows);
            if changed {
                self.plain.publish(&rows);
            } else {
                self.plain.spare = Some(rows);
            }
            reset = true;
            Payload::Plain(self.plain.current.clone().unwrap())
        };
        let base = self.revision;
        self.revision += u64::from(changed);
        self.items = Some(items);
        self.now = plant.now;
        ProductionDelta {
            base,
            stream: self.stream.clone(),
            revision: self.revision,
            now: self.now,
            reset,
            payload,
        }
    }
}
