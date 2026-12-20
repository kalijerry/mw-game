//! 宿主接入：物品表、地形场与读档后的整理。

use crate::field::stack_limit;
use crate::DropsSystem;
use mw_drops::Field;
use mw_items::{ItemId, ItemRegistry};
use std::sync::Arc;

impl DropsSystem {
    /// 接入物品表：堆叠上限取自表，新旧掉落物补全稳定键，并按键对齐物品编号。
    pub fn with_items(mut self, items: Arc<ItemRegistry>) -> Self {
        self.items = Some(items);
        self.finish_load();
        self
    }

    /// 接入宿主地形场（实心、水、流速），不再使用默认平地。
    pub fn with_field(mut self, field: Arc<dyn Field + Send + Sync>) -> Self {
        self.field = Some(field);
        self
    }

    /// 某物品编号的堆叠上限。
    pub fn limit_of(&self, item: u32) -> u32 {
        stack_limit(&self.items, item, self.max_stack)
    }

    /// 读档或接入物品表后整理：旧档里编号为 0 的重新编号，补稳定键，按键对齐编号。
    pub(crate) fn finish_load(&mut self) {
        self.drops.renumber_zero();
        self.tag_keys();
        if let Some(reg) = self.items.clone() {
            self.drops.remap_items(&|k| reg.id(k).map(|ItemId(i)| i));
        }
    }

    /// 给还没有稳定键的掉落物补键。没有物品表时什么也不做。
    pub(crate) fn tag_keys(&mut self) {
        if let Some(reg) = self.items.clone() {
            self.drops
                .fill_keys(&|i| ((i as usize) < reg.len()).then(|| reg.get(ItemId(i)).key.clone()));
        }
    }

    /// 旧文本命令与旧接口改动集合后调用：补键并使域内修订加一。
    pub(crate) fn touched(&mut self) {
        self.tag_keys();
        self.rev = self.rev.saturating_add(1);
    }
}
