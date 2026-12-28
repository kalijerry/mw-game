//! 接口的指定名单：导出口送名单里的东西，导入口按名单收或拒收。

use super::{PortUse, Ports, UpgradeCard, EXPORT, IMPORT};
use crate::VaultNet;
use mw_items::ItemId;
use mw_world::BlockPos;

impl Ports {
    /// 导入口收不收 `item`：名单空着什么都收，否则只收名单里的；装了反相卡反过来。
    pub(super) fn admits(list: &[ItemId], invert: bool, item: ItemId) -> bool {
        list.is_empty() || list.contains(&item) != invert
    }
}

impl VaultNet {
    /// `pos` 处接口指定的物品。
    pub fn port_items(&self, pos: BlockPos) -> &[ItemId] {
        self.ports.filters.get(&pos).map_or(&[], Vec::as_slice)
    }

    /// `pos` 处的导入口名单是不是“列出的不收”。
    pub fn port_inverted(&self, pos: BlockPos) -> bool {
        self.card_count(pos, UpgradeCard::Invert) > 0
    }

    /// 把指定名单和液体整个换掉；名单超出指定格的部分丢掉。
    pub(crate) fn set_filter(&mut self, pos: BlockPos, mut items: Vec<ItemId>, fluid: Option<u32>) {
        items.truncate(usize::from(self.filter_slots(pos)));
        if items.is_empty() {
            self.ports.filters.remove(&pos);
        } else {
            self.ports.filters.insert(pos, items);
        }
        match fluid {
            Some(fluid) => self.ports.fluids.insert(pos, fluid),
            None => self.ports.fluids.remove(&pos),
        };
    }

    /// 手持 `item` 右键接口：名单里有就去掉，没有就加上。只有一格时直接换成它。
    fn toggle_filter(&mut self, pos: BlockPos, item: ItemId) -> PortUse {
        let slots = usize::from(self.filter_slots(pos));
        let mut list = self.port_items(pos).to_vec();
        let done = if let Some(at) = list.iter().position(|&i| i == item) {
            list.remove(at);
            PortUse::Cleared
        } else if list.len() < slots {
            list.push(item);
            PortUse::Set(item)
        } else if slots == 1 {
            list = vec![item];
            PortUse::Set(item)
        } else {
            return PortUse::Full;
        };
        self.set_filter(pos, list, self.port_fluid(pos));
        done
    }

    /// 右键 `pos`。`name` 是该格方块名，`held` 是手上的物品种类。
    pub fn use_port(&mut self, pos: BlockPos, name: &str, held: Option<ItemId>) -> PortUse {
        match name {
            crate::signal_port::SIGNAL_BLOCK => self.use_signal(pos, held),
            IMPORT => held.map_or(PortUse::Import, |item| self.toggle_filter(pos, item)),
            EXPORT => match held {
                None => PortUse::Shows(self.port_items(pos).first().copied()),
                Some(item) => self.toggle_filter(pos, item),
            },
            _ => PortUse::Nothing,
        }
    }
}
