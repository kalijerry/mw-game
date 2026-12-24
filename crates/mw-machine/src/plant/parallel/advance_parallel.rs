//! 从 `parallel` 拆出：`advance_parallel`、`lines`。

use super::*;

// 只有独立网窗口会就地更新线路；不能改写旧事件的共享回执。
pub(super) fn lines(flows: &mut Arc<mw_power::Allocation>) -> &mut Vec<u64> {
    &mut Arc::make_mut(flows).link_used
}

impl Plant {
    /// Advance a shared grid with the caller's worker budget. Unsupported consumers,
    /// topology or priority changes run through the unmodified event driver.
    pub fn advance_parallel(
        &mut self,
        target_ms: u64,
        pool: &impl PageExecutor,
        page_size: usize,
    ) -> Result<ParallelStats, &'static str> {
        if target_ms < self.now || page_size == 0 {
            return Err("invalid target or page size");
        }
        self.close_resident();
        self.live.invalidate();
        let mut stats = ParallelStats::default();
        let bad_client = self
            .clients
            .iter()
            .any(|(_, c)| !c.supports_parallel_window());
        if self.fair_turns
            || bad_client
            || !self.allocator.supports_flow_windows()
            || !self.private_machines()
        {
            self.advance_to(target_ms)?;
            stats.fallback_solves += 1;
            return Ok(stats);
        }
        if !self.clients.is_empty() {
            if self.parallel.dense.is_some() || self.parallel.window.is_some() {
                self.parallel.invalidate();
            }
            if self.parallel.cells.len() != self.machines.len() {
                self.parallel.cells = self.machines.values().cloned().collect();
            }
            return self.advance_parallel_clients(target_ms, pool, page_size);
        }
        self.flush_ports();
        self.ports.mark_stale();
        self.parallel.prepare_dispatch(pool, page_size);
        if self.parallel.cells.len() != self.machines.len() {
            self.parallel.cells = self.machines.values().cloned().collect();
        }
        loop {
            let (mut window, mut plan) = match self.parallel.window {
                Some(w) => (w, None),
                None => {
                    let Some(plan) = self.plan(pool, page_size) else {
                        self.advance_to(target_ms)?;
                        stats.fallback_solves += 1;
                        return Ok(stats);
                    };
                    match &plan.network {
                        Network::Star => stats.star_solves += 1,
                        Network::Radial => stats.radial_solves += 1,
                        Network::Mesh(_) => stats.mesh_solves += 1,
                    }
                    (plan.window, Some(plan))
                }
            };
            if plan.is_none() && target_ms == self.now {
                self.parallel
                    .publish_lines(lines(&mut self.flows), pool, page_size)?;
                return Ok(stats);
            }
            if window.left == 0 {
                return Err("machine sequence exhausted");
            }
            let dt = (target_ms - self.now).min(window.left);
            if dt > window.safe {
                return Err("machine energy counter exhausted");
            }
            let boundary = dt == window.left;
            let shared = window.common.as_mut().map(|c| c.step(dt, boundary));
            let state = &mut self.parallel;
            if boundary || shared.is_none() || state.dense.is_none() {
                state.publish_lines(lines(&mut self.flows), pool, page_size)?;
            }
            if let Some(d) = shared.filter(|_| !boundary) {
                if state.dense.is_some() {
                    state.step_dense(d, lines(&mut self.flows), pool, page_size)?;
                    stats.dense_steps += 1;
                } else if plan.as_ref().is_some_and(|p| p.idle.is_none())
                    && state.cells.len() == self.next_id
                {
                    state.dense = Some(Dense::start(
                        &state.cells,
                        plan.as_mut().and_then(|p| p.rows.take()),
                        window.limit,
                        d,
                        pool,
                        page_size,
                    ));
                }
            }
            if state.dense.is_none() || boundary {
                let dense = state.dense.take();
                let len = if plan.is_some() || dense.is_some() {
                    state.cells.len()
                } else {
                    window.limit
                };
                pool.for_each(&mut state.cells[..len], page_size, |start, cells| {
                    for (i, cell) in cells.iter().enumerate() {
                        let index = start + i;
                        let mut machine = write_lock(cell);
                        if let Some(p) = &plan {
                            if p.idle.as_ref().is_some_and(|mask| mask[index]) {
                                machine.last_wait = Wait::None;
                                continue;
                            }
                            if index >= window.limit {
                                machine.last_wait = Wait::SourceShort;
                                continue;
                            }
                            machine.last_wait = Wait::None;
                            if machine.batches.is_empty() {
                                machine.start(1);
                            }
                        }
                        if let Some(rows) = &dense {
                            rows.finish(index, &mut machine);
                            if index >= window.limit {
                                continue;
                            }
                        }
                        machine.advance_window(dt, boundary, shared);
                    }
                });
            }
            state.window = None;
            if let Some(p) = plan {
                self.flows = Arc::new(p.flows);
                if let Network::Mesh(Some(ring)) = p.network {
                    state.wiring = Some(Wiring::closed(ring));
                }
            }
            if boundary {
                state.wiring = None;
            }
            self.grid.advance(&self.flows, dt);
            self.now += dt;
            stats.skipped_ms += dt.saturating_sub(window.first);
            if !boundary {
                window.left -= dt;
                window.safe -= dt;
                window.first = window.first.saturating_sub(dt);
                self.parallel.window = Some(window);
                return Ok(stats);
            }
        }
    }
}
