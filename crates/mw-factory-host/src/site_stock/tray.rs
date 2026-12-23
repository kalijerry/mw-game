//! 出货盘：站点做好的东西放在这里，管线只取不放。

use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use std::collections::BTreeMap;

/// 一只出货盘：物品编号到件数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tray(pub(crate) BTreeMap<u32, u32>);

impl Tray {
    pub(super) fn remove(&mut self, item: u32, n: u32) -> u32 {
        let Some(have) = self.0.get_mut(&item) else {
            return 0;
        };
        let got = n.min(*have);
        *have -= got;
        if *have == 0 {
            self.0.remove(&item);
        }
        got
    }
}

impl ItemStore for Tray {
    fn give(&mut self, _: Stack) -> u32 {
        0
    }
    fn put_back(&mut self, stack: Stack) -> u32 {
        if stack.count > 0 {
            *self.0.entry(stack.item).or_default() += stack.count;
        }
        stack.count
    }
    fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        let item = *self.0.keys().find(|&&i| filter(i))?;
        let count = self.remove(item, max);
        (count > 0).then_some(Stack { item, count })
    }
    fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        let (&item, &count) = self.0.iter().find(|(&i, _)| filter(i))?;
        Some(Stack { item, count })
    }
    fn held(&self, item: u32) -> Option<u32> {
        Some(self.0.get(&item).copied().unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 盘不收外来的货，但刚取走、对方不收的要收得回来。
    #[test]
    fn refused_goods_return_to_the_tray() {
        let mut tray = Tray(BTreeMap::from([(7, 5)]));
        let got = tray.take(5, &|_| true).unwrap();
        assert_eq!(tray.give(got), 0);
        assert_eq!(tray.put_back(got), 5);
        assert_eq!(tray.held(7), Some(5));
    }
}
