//! [`Side`] 记观察的动作。

use crate::side::Side;
use mw_world::BlockRegistry;

impl Side {
    /// 记一格的方块名。
    pub fn see_block(&mut self, label: &str, rel: [i32; 3]) {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let name = self
            .game
            .block(pos)
            .and_then(|id| self.game.registry().def(id))
            .map_or_else(String::new, |def| def.name.to_string());
        self.seen.push((label.into(), name));
    }

    /// 记整个背包里有什么，连光标上的。
    pub fn see_bag(&mut self) {
        let slots = self.inv.inv.slots().iter().chain(self.inv.pack.slots());
        let mut bag = std::collections::BTreeMap::new();
        for stack in slots.flatten() {
            *bag.entry(self.items.get(stack.item).key.clone())
                .or_insert(0) += stack.count;
        }
        self.seen.push(("整个背包".into(), format!("{bag:?}")));
        let cursor = self.describe(self.inv.cursor.0);
        self.seen.push(("光标".into(), cursor));
    }

    /// 记背包里某样东西的件数。
    pub fn see_count(&mut self, key: &str) {
        let n = self.count(key).to_string();
        self.seen.push((format!("背包 {key}"), n));
    }

    /// 记到现在为止的最低生命值。
    pub fn see_health(&mut self) {
        let hp = self.lowest.to_string();
        self.seen.push(("生命".into(), hp));
    }

    /// 背包里一共有几件。
    pub fn count(&self, key: &str) -> u32 {
        let item = self.items.id(key).expect(key);
        let slots = self.inv.inv.slots().iter().chain(self.inv.pack.slots());
        let held = slots.flatten().filter(|s| s.item == item);
        held.map(|s| s.count).sum()
    }
}
