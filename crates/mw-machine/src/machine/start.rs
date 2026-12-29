//! 从 `machine` 拆出：`start`、`load`、`progress` 等。

use super::*;

impl Machine {
    /// Start `n` batches, which the caller got from `startable` and power for.
    pub(crate) fn start(&mut self, n: u64) {
        // Out of `self` while batches start, so the fluid side can borrow it.
        let Some(mut order) = self.order.take() else {
            return;
        };
        if n == 1 && self.try_start_solid(&mut order) {
            self.order = Some(order);
            return;
        }
        if self.slots == 1 && n == 1 {
            self.batches.general().reserve_exact(1);
        }
        for _ in 0..n {
            let runs = self.bulk_runs(&order);
            let inputs = scaled(&order.recipe.inputs, runs);
            let outputs = scaled(&order.recipe.outputs, runs);
            for &(item, k) in &inputs {
                self.input.extract(item, k);
            }
            for &(item, k) in &outputs {
                self.output.reserve(item, k);
            }
            let mut recipe = (*order.recipe).clone();
            recipe.fluids = self.racked_fluids(&recipe.fluids);
            let fluid_out = self.take_fluids(&recipe);
            let mut mode = self.hastened(order.recipe.modes[order.mode]);
            mode.duration_ms = self.warmed(order.recipe.id, mode.duration_ms);
            mode.duration_ms += self.take_flush(order.recipe.id);
            mode.duration_ms += self.take_setup(order.recipe.id);
            self.batches.general().push(Batch {
                seq: self.next_seq,
                recipe_id: order.recipe.id,
                min_tier: order.recipe.min_tier,
                mode,
                progress_ms: 0,
                inputs,
                outputs,
                fluid_in: recipe.fluids.inputs.clone(),
                fluid_out,
            });
            self.next_seq += 1;
            if let Some(budget) = &mut self.start_budget {
                *budget = budget.saturating_sub(1);
            }
            order.remaining -= u64::from(runs);
        }
        self.order = Some(order);
    }

    pub(crate) fn load(&self, id: usize, mode: Mode, min_tier: u8) -> LoadReq {
        // A blocked machine asks for a tier no port has, so it is never granted and
        // every scheduling path leaves its batches where they are.
        let blocked = self.is_blocked();
        LoadReq {
            id,
            port: self.port,
            min_tier: if blocked { u8::MAX } else { min_tier },
            demand: mode.power.max(u64::from(blocked)),
        }
    }

    pub(crate) fn progress(&mut self, dt_ms: u64, powered: &[bool]) {
        self.advance_heat_and_progress(dt_ms, powered);
    }

    pub(crate) fn advance(&mut self, dt_ms: u64, powered: &[bool]) {
        self.progress(dt_ms, powered);
        if self.try_finish_solid() {
            return;
        }
        self.batches.general().retain(|batch| {
            if batch.progress_ms < batch.mode.duration_ms {
                return true;
            }
            for &(item, k) in &batch.outputs {
                self.output.commit(item, k);
            }
            for (i, &(f, k)) in batch.fluid_out.iter().enumerate() {
                self.reserved_out[i] -= k;
                let _ = self.tanks_out[i]
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .fill(f, k);
            }
            false
        });
    }
}
