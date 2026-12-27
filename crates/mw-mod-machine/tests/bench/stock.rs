//! 整链测试的账本：喂上游做出来的料给一台真机器，产物记回同一本账。

use std::collections::BTreeMap;

use mw_machine::ItemIo;

use super::{matches, powered};

/// 手头有的料：流体记毫升，物品记件数。
#[derive(Default)]
pub struct Stock(BTreeMap<String, u64>);

impl Stock {
    pub fn add(&mut self, key: &str, n: u64) {
        *self.0.entry(key.to_owned()).or_default() += n;
    }

    pub fn take(&mut self, key: &str, n: u64) {
        let have = self.0.entry(key.to_owned()).or_default();
        assert!(*have >= n, "{key} 只有 {have}，要 {n}");
        *have -= n;
    }

    pub fn has(&self, key: &str) -> u64 {
        self.0.get(key).copied().unwrap_or(0)
    }
}

/// 开 `times` 台 `device` 各做一批出 `key` 的配方。
pub fn run(
    stock: &mut Stock,
    device: &str,
    tier: u8,
    inputs: &[(&str, u32)],
    key: &str,
    times: u32,
) {
    for _ in 0..times {
        let (mut shop, spot) = powered(device, tier);
        let recipe = shop
            .recipes_at(spot)
            .into_iter()
            .find(|r| matches(&shop, r, inputs, key))
            .unwrap_or_else(|| panic!("{device} 没有 {inputs:?} → {key}"));
        shop.set_recipe_choice(spot, Some(recipe.id)).unwrap();
        let mut tank = 0;
        for &(k, n) in inputs {
            stock.take(k, u64::from(n));
            if let Some(f) = shop.fluid_id(k) {
                shop.with_machine(spot, |m| {
                    m.tanks_in[tank].write().unwrap().fill(f, n).unwrap();
                })
                .unwrap();
                tank += 1;
            } else {
                let id = shop.items().id(k).unwrap().0;
                shop.with_machine(spot, |m| ItemIo::insert(m, id, n))
                    .unwrap();
            }
        }
        shop.advance(120_000).unwrap();
        for &(f, _) in &recipe.fluids.outputs {
            let name = shop.fluid_key(f).unwrap().to_owned();
            let held: u32 = shop
                .read_machine(spot, |m| {
                    m.tanks_out
                        .iter()
                        .filter_map(|t| t.read().unwrap().contents())
                        .filter(|c| c.0 == f)
                        .map(|c| c.1)
                        .sum()
                })
                .unwrap();
            assert!(held > 0, "{device} 没做出 {name}");
            stock.add(&name, u64::from(held));
        }
        for &(i, n) in &recipe.outputs {
            let name = shop.items().get(mw_items::ItemId(i)).key.clone();
            let held = shop.read_machine(spot, |m| m.output.count(i)).unwrap();
            assert!(held >= n, "{device} 没做出 {name}");
            stock.add(&name, u64::from(held));
        }
    }
}
