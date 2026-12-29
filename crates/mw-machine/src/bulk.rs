//! 整批结算：一批吞下多份配方，工时与功率仍按一份算。并行熔炉靠它一次熔几千到几十万件，
//! 推进开销与单件相同，不随数量增长。带流体的配方不并批。

use crate::machine::{Machine, Order};
use crate::ItemId;

impl Machine {
    /// 一批最多并成 `n` 份配方（至少 1）。只影响之后开工的批次。
    pub fn set_bulk(&mut self, n: u32) {
        self.bulk = n.max(1);
    }

    /// 当前一批最多并成几份配方。
    pub fn bulk(&self) -> u32 {
        self.bulk
    }

    /// 调整同时在制的工位数（至少 1）。已开工的批次不会被丢弃。
    pub fn set_slots(&mut self, slots: usize) {
        self.slots = slots.max(1);
    }

    /// 当前同时在制的工位数。
    pub fn slots(&self) -> usize {
        self.slots
    }

    /// 调整机器档位与供电端口档位（由工艺结构宿主按蓝图能力更新）。
    pub fn set_tier(&mut self, tier: u8) {
        self.tier = tier;
        self.port.tier = tier;
    }

    /// 累计已开出的批序号（只增不减，供宿主追踪新开批次）。
    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    /// 设置最多还能新开的批数（`None` 不限，`Some(n)` 由宿主按耗材余额核定；不入档）。
    pub fn set_start_budget(&mut self, budget: Option<u64>) {
        self.start_budget = budget;
    }

    /// 这一批实际并几份：受上限、订单余量、进料和出料空位限制；调用方已确认至少一份能开工。
    pub(crate) fn bulk_runs(&self, order: &Order) -> u32 {
        let recipe = &order.recipe;
        if self.bulk == 1 || recipe.fluids != Default::default() {
            return 1;
        }
        let fit = recipe
            .inputs
            .iter()
            .map(|&(item, k)| self.input.count(item) / k.max(1))
            .chain(
                recipe
                    .outputs
                    .iter()
                    .map(|&(item, k)| self.output.space(item) / k.max(1)),
            )
            .min()
            .unwrap_or(1);
        let left = u32::try_from(order.remaining).unwrap_or(u32::MAX);
        fit.min(self.bulk).min(left).max(1)
    }
}

/// 配方各项乘上份数。
pub(crate) fn scaled(items: &[(ItemId, u32)], runs: u32) -> Vec<(ItemId, u32)> {
    items
        .iter()
        .map(|&(item, k)| (item, k.saturating_mul(runs)))
        .collect()
}
