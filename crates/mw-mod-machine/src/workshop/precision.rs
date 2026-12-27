//! 单台机器的良率入口：读数是机器档位，规则在 `mw_yield`，登记表在 `mw_content::precision`。
//!
//! 分级只改下给机器的那一份配方：合格数和废料写进产出，开工时随批次锁定。
//! 档位不够的订单抬高配方的最低档位，机器照常报“档位不够”。

use std::collections::BTreeMap;

use mw_content::precision::Graded;
use mw_items::ItemRegistry;
use mw_machine::{ItemId, Recipe};
use mw_yield::{grade, Reading, PRECISION};

/// 按产品物品号查到的分级要求。
#[derive(Default, PartialEq, Eq)]
pub(super) struct Precision(BTreeMap<ItemId, (u8, Option<ItemId>)>);

impl Precision {
    pub(super) fn new(items: &ItemRegistry, graded: &[Graded]) -> Self {
        let id = |key: &str| items.id(key).map(|i| i.0);
        let rules = graded
            .iter()
            .filter_map(|g| Some((id(g.product)?, (g.full_tier, id(g.scrap)))));
        Self(rules.collect())
    }

    /// `tier` 档机器实际接到的配方。没登记的产品原样返回。
    pub(super) fn apply(&self, mut recipe: Recipe, tier: u8) -> Recipe {
        let first = recipe.outputs.first().copied();
        let Some((nominal, &(full, scrap))) =
            first.and_then(|(item, n)| Some((n, self.0.get(&item)?)))
        else {
            return recipe;
        };
        // 读数 2 是满产档，每低一档减一。
        let margin = (u32::from(tier) + 2).checked_sub(u32::from(full));
        let batch = margin.and_then(|value| {
            let reading = Reading {
                scale: &PRECISION,
                value,
            };
            grade(nominal, &[reading])
        });
        let Some(batch) = batch else {
            // 低两档以上，或标称件数太少凑不出一件合格品。
            let need = if margin.is_none() {
                full.saturating_sub(2)
            } else {
                full
            };
            recipe.min_tier = recipe.min_tier.max(need);
            return recipe;
        };
        if let Some(output) = recipe.outputs.first_mut() {
            output.1 = batch.good;
        }
        if let Some(item) = scrap.filter(|_| batch.scrap > 0) {
            recipe.outputs.push((item, batch.scrap));
        }
        recipe
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_machine::Mode;

    fn made(tier: u8, nominal: u32) -> (Vec<(ItemId, u32)>, u8) {
        let rules = Precision(BTreeMap::from([(7, (6, Some(9)))]));
        let recipe = Recipe {
            id: 1,
            min_tier: 1,
            inputs: vec![(3, 1)],
            outputs: vec![(7, nominal)],
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: 1,
                power: 0,
            }],
        };
        let got = rules.apply(recipe, tier);
        (got.outputs, got.min_tier)
    }

    #[test]
    fn machine_tier_decides_the_good_count() {
        assert_eq!(made(7, 8), (vec![(7, 8)], 1));
        assert_eq!(made(6, 8), (vec![(7, 8)], 1));
        assert_eq!(made(5, 8), (vec![(7, 7), (9, 1)], 1));
        assert_eq!(made(4, 8), (vec![(7, 6), (9, 2)], 1));
        assert_eq!(made(3, 8), (vec![(7, 8)], 4));
        assert_eq!(made(5, 1), (vec![(7, 1)], 6));
    }

    #[test]
    fn undeclared_products_are_untouched() {
        let rules = Precision::default();
        let recipe = Recipe {
            id: 1,
            min_tier: 2,
            inputs: vec![],
            outputs: vec![(7, 8)],
            fluids: Default::default(),
            modes: vec![],
        };
        assert_eq!(rules.apply(recipe.clone(), 1), recipe);
    }
}
