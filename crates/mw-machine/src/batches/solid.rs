//! 单槽无流体配方的内联开完工与免除法可开工判定。
use super::{Batches, Single};
use crate::machine::{Block, Machine, Order};
use crate::Recipe;

impl Machine {
    /// 单槽单批的无流体配方（输入、输出各至多两项）直接写入内联槽，避免堆分配。
    pub(crate) fn try_start_solid(&mut self, order: &mut Order) -> bool {
        let recipe = &order.recipe;
        if self.slots != 1
            || !self.batches.is_empty()
            || !recipe.fluids.inputs.is_empty()
            || !recipe.fluids.outputs.is_empty()
            || recipe.inputs.len() > 2
            || recipe.outputs.len() > 2
        {
            return false;
        }
        let runs = self.bulk_runs(order);
        let mut inputs = [(0, 0); 2];
        for (i, &(item, k)) in recipe.inputs.iter().enumerate() {
            let qty = k.saturating_mul(runs);
            self.input.extract(item, qty);
            inputs[i] = (item, qty);
        }
        let mut outputs = [(0, 0); 2];
        for (i, &(item, k)) in recipe.outputs.iter().enumerate() {
            let qty = k.saturating_mul(runs);
            self.output.reserve(item, qty);
            outputs[i] = (item, qty);
        }
        let mut mode = self.hastened(recipe.modes[order.mode]);
        mode.duration_ms += self.take_setup(recipe.id);
        self.batches = Batches::Simple(Single {
            seq: self.next_seq,
            recipe_id: recipe.id,
            min_tier: recipe.min_tier,
            in_len: recipe.inputs.len() as u8,
            out_len: recipe.outputs.len() as u8,
            mode,
            progress_ms: 0,
            inputs,
            outputs,
        });
        self.next_seq += 1;
        if let Some(budget) = &mut self.start_budget {
            *budget = budget.saturating_sub(1);
        }
        order.remaining -= u64::from(runs);
        true
    }

    /// 内联单批完成时直接提交输出并清空，免堆释放；非内联批次返回 `false`。
    pub(crate) fn try_finish_solid(&mut self) -> bool {
        let Batches::Simple(b) = &self.batches else {
            return false;
        };
        if b.is_done() {
            let (outputs, len) = b.outputs_copy();
            for &(item, k) in &outputs[..len] {
                self.output.commit(item, k);
            }
            self.batches.clear();
        }
        true
    }

    /// 检查给定配方在当前库存下最多还能开几批。
    pub(crate) fn startable_recipe(&self, recipe: &Recipe, cap: u64) -> Result<u64, Block> {
        let mut n = cap;
        if n == 1 {
            for &(item, k) in &recipe.inputs {
                if self.input.count(item) < k.max(1) {
                    return Err(Block::MissingInput(item));
                }
            }
            for &(item, k) in &recipe.outputs {
                if self.output.space(item) < k.max(1) {
                    return Err(Block::OutputFull(item));
                }
            }
        } else {
            for &(item, k) in &recipe.inputs {
                let fit = u64::from(self.input.count(item) / k.max(1));
                if fit == 0 {
                    return Err(Block::MissingInput(item));
                }
                n = n.min(fit);
            }
            for &(item, k) in &recipe.outputs {
                let fit = u64::from(self.output.space(item) / k.max(1));
                if fit == 0 {
                    return Err(Block::OutputFull(item));
                }
                n = n.min(fit);
            }
        }
        if !recipe.fluids.inputs.is_empty() || !recipe.fluids.outputs.is_empty() {
            n = n.min(self.fluid_limit(recipe)?);
        }
        Ok(n)
    }
}
