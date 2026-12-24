//! 从 `survival` 拆出：`drop_of`、`block_of`、`creative_kit` 等。

use super::*;

impl Bindings {
    /// 生存模式破坏这个方块时掉落的物品；显式无掉落或需剪刀完整回收返回 `None`，未单独配置时退回 [`Self::item_of`]。
    pub fn drop_of(&self, block: BlockId) -> Option<ItemId> {
        if self.no_drop.contains(&block) || self.shears_only.contains(&block) {
            return None;
        }
        self.drops
            .get(&block)
            .copied()
            .or_else(|| self.item_of(block))
    }

    /// 手持这个物品能放下的方块。
    pub fn block_of(&self, item: ItemId) -> Option<BlockId> {
        self.to_block.get(&item).copied()
    }

    /// 创造模式的初始背包：空的。方块从创造物品栏（按 E）里取，切换模式不会往背包里塞东西。
    pub fn creative_kit(&self, items: &ItemRegistry, _blocks: &dyn BlockRegistry) -> PlayerInv {
        let mut p = PlayerInv::new();
        p.sync(items);
        p
    }
}

impl Survival<'_> {
    /// 重借本帧背包，复用物品表且不克隆库存。
    pub(crate) fn borrow_frame(&mut self) -> Survival<'_> {
        Survival {
            inv: self.inv,
            items: self.items,
            mode: self.mode,
        }
    }

    /// 右键放置用的方块和手：主手能放就用主手，否则在主手未持有专用右键物品时试副手。
    pub fn placing(&self, bindings: &Bindings) -> Option<(BlockId, Hand)> {
        if let Some(b) = self.held_block(bindings) {
            return Some((b, Hand::Main));
        }
        if let Some(held) = self.inv.held().filter(|h| h.count > 0) {
            let def = self.items.get(held.item);
            if def.food.is_some()
                || matches!(
                    def.key.as_str(),
                    "bucket"
                        | "bucket_water"
                        | "bucket_lava"
                        | "flow_tool"
                        | "labeler"
                        | "route_remote_orderer"
                        | "dispatch_disk"
                )
            {
                return None;
            }
        }
        let b = bindings.block_of(self.inv.off_held()?.item)?;
        Some((b, Hand::Off))
    }

    /// 放置成功后从放置用的那只手扣一件。创造模式不扣。
    pub fn consume_from(&mut self, hand: Hand) {
        match hand {
            Hand::Main => self.consume_placed(),
            Hand::Off if self.mode == Mode::Survival => {
                self.inv.off.take_from(0, 1);
            }
            Hand::Off => {}
        }
    }

    /// 手持格里能放下的方块。
    pub fn held_block(&self, bindings: &Bindings) -> Option<BlockId> {
        bindings.block_of(self.inv.held()?.item)
    }

    /// 放置成功后扣一件。创造模式不扣。
    pub fn consume_placed(&mut self) {
        if self.mode == Mode::Survival {
            self.inv.inv.take_from(self.inv.selected, 1);
        }
    }

    /// 机器还出的物品或界面退还的物品，收进背包，放不下的原样返回。
    pub fn give_all(&mut self, stacks: impl IntoIterator<Item = ItemStack>) -> Vec<ItemStack> {
        stacks
            .into_iter()
            .filter_map(|s| self.inv.give(self.items, s))
            .collect()
    }
}
