//! 备料：按图纸算出要多少东西，发下来装进工程仓和旁边的箱子。

use super::Hall;
use crate::bot::{Bot, Stuck};
use crate::make::boxed;
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 箱子和工程仓都是 27 格。
const SLOTS: u32 = 27;
/// 一排摆几只。
const PER_ROW: i32 = 8;

impl Bot {
    /// 图纸上缺的东西，按物品键记件数。
    fn bill(&self, hall: &Hall) -> Result<BTreeMap<String, u32>, Stuck> {
        let mut bill = BTreeMap::new();
        for name in hall.print.layout().into_values() {
            let base = name.split(':').next().unwrap_or(name);
            let block = self.game.registry().lookup(&format!("base:{base}"));
            let item = block.and_then(|b| self.bindings().item_of(b));
            let item = item.ok_or_else(|| format!("图上的 {base} 没有物品"))?;
            *bill.entry(self.items.get(item).key.clone()).or_default() += 1;
        }
        Ok(bill)
    }

    /// 摆工程仓和箱子，装满图纸要的料。
    pub(super) fn stock_depot(&mut self, hall: &Hall) -> Result<(), Stuck> {
        // 一叠一叠地分好。施工机器人要在工程仓里，排在第一个。
        let mut stacks = vec![("robot_builder".to_owned(), 1)];
        for (key, mut n) in self.bill(hall)? {
            let most = self.items.max_stack(self.id(&key)?);
            while n > 0 {
                let take = n.min(most);
                stacks.push((key.clone(), take));
                n -= take;
            }
        }
        for (i, batch) in stacks.chunks(SLOTS as usize).enumerate() {
            let i = i as i32;
            let item = if i == 0 { "work_depot" } else { "chest" };
            let at = hall
                .terminal
                .offset([(i % PER_ROW) * 2, 0, -5 - (i / PER_ROW) * 3]);
            self.give(item, 1)?;
            self.place_firmly(item, at)?;
            for (key, n) in batch {
                self.give(key, *n)?;
            }
            self.load_box(at, batch)?;
        }
        Ok(())
    }

    /// 打开 `at` 处的箱子，把 `goods` 里这些种类的东西全放进去。
    pub(crate) fn load_box(&mut self, at: BlockPos, goods: &[(String, u32)]) -> Result<(), Stuck> {
        self.open(at, |o| o.chest.is_some())?;
        let mut to = 0;
        for slot in 0..self.inv.inv.slots().len() {
            let Some(s) = self.inv.inv.get(slot) else {
                continue;
            };
            let key = &self.items.get(s.item).key;
            if !goods.iter().any(|(k, _)| k == key) {
                continue;
            }
            let free = |bot: &mut Bot, k: usize| {
                let chest = bot.game.chest_at(at)?;
                let chest = chest.read().unwrap_or_else(|e| e.into_inner());
                Some(chest.slots().get(k)?.is_none())
            };
            while !free(self, to).ok_or("箱子装不下了")? {
                to += 1;
            }
            self.click_slot(slot)?;
            self.click(boxed(at, 4, to, s.count))?;
            to += 1;
        }
        Ok(())
    }
}
