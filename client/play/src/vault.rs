//! 世界里的库网：方块摆放、盘架里的盘和存档。
//!
//! 本模块只连接世界和 `mw-vault-site`。终端界面、取放物品的操作各有自己的层，
//! 通过 [`VaultNet`] 的几个小接口交换数据。

use mw_items::ItemRegistry;
use mw_save::{load_all, save_all, Persist, StateStore};
use mw_vault::channels::Verdict;
use mw_vault::media::{Medium, Store};
use mw_vault::Key;
use mw_vault_site::{Racks, Site};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

/// 盘架状态在存档里的域名。
const RACKS_DOMAIN: &str = "vault-racks";

pub struct VaultNet {
    site: Site,
    racks: Racks,
}

struct RacksSave<'a> {
    racks: &'a mut Racks,
    items: &'a ItemRegistry,
}

impl Persist for RacksSave<'_> {
    fn domain(&self) -> &'static str {
        RACKS_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let items = self.items;
        self.racks.save(&|k: Key| {
            ((k as usize) < items.len()).then(|| items.get(mw_items::ItemId(k)).key.clone())
        })
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let items = self.items;
        let dropped = self
            .racks
            .load(bytes, &|n: &str| items.id(n).map(|i| i.0))?;
        if dropped > 0 {
            eprintln!("库网存档里有 {dropped} 项物品当前不存在，已丢弃");
        }
        Ok(())
    }
}

/// 存储盘物品对应的盘：`vault_disk_N` 是物品盘，`vault_disk_fluid_N` 是流体盘，N 为 1 至 4。
pub fn disk_for(item_key: &str) -> Option<Store> {
    let name = item_key.strip_prefix("vault_disk_")?;
    let (medium, tier) = match name.strip_prefix("fluid_") {
        Some(t) => (Medium::Fluid, t),
        None => (Medium::Item, name),
    };
    Store::disk(medium, tier.parse().ok()?)
}

impl VaultNet {
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            site: Site::new(blocks),
            racks: Racks::new(),
        }
    }

    /// 世界事件入账。盘架被拆后盘和内容留在原位置，原地重新放下盘架就恢复；
    /// 物品栈暂时不能携带内容，所以不把盘还给背包，随身带走盘等物品实例数据落地后再做。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        self.site.apply(world, events);
    }

    pub fn site(&self) -> &Site {
        &self.site
    }

    pub fn racks(&mut self) -> &mut Racks {
        &mut self.racks
    }

    /// 一台设备当前的通道结果。
    pub fn verdict(&self, pos: BlockPos) -> Option<Verdict> {
        self.site.verdicts().remove(&pos)
    }

    pub fn save_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let save = RacksSave {
            racks: &mut self.racks,
            items,
        };
        save_all(store, &[&save])
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    pub fn load_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let mut save = RacksSave {
            racks: &mut self.racks,
            items,
        };
        load_all(store, &mut [&mut save])
    }
}
