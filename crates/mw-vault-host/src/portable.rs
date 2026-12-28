//! 便携存储盘：装在身上的一张盘。拿着右键把主背包（快捷栏以外）里能收的东西收进去，
//! 潜行右键倒回背包。内容记在物品上，规则与普通盘相同（一级盘的种类和总量上限）。

use crate::{Medium, DISK_ENTRY};
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_mod_vault::disk_for;
use mw_vault::media::Store;
use mw_vault_site::{decode_disk, encode_disk};

/// 便携存储盘的物品登记键。
pub const PORTABLE_ITEM: &str = "vault_pocket_disk";

fn read(items: &ItemRegistry, disk: ItemStack) -> Option<Store> {
    let fresh = disk_for("vault_disk_1")?;
    debug_assert_eq!(fresh.medium, Medium::Item);
    let Some(bytes) = items.entry(disk, DISK_ENTRY) else {
        return Some(fresh);
    };
    // 内容读不出时不动它，免得把东西覆盖掉。
    let key_of = |n: &str| items.id(n).map(|i| i.0);
    decode_disk(&bytes, &key_of).ok().map(|(disk, _)| disk)
}

fn write(items: &ItemRegistry, mut stack: ItemStack, store: &Store) -> ItemStack {
    let name = |k: u32| ((k as usize) < items.len()).then(|| items.get(ItemId(k)).key.clone());
    stack.count = 1;
    items.with_entry(stack, DISK_ENTRY, Some(encode_disk(store, &name)))
}

/// 盘里装着什么：物品和件数。
pub fn portable_contents(items: &ItemRegistry, disk: ItemStack) -> Vec<(ItemId, u64)> {
    let store = read(items, disk);
    store.map_or_else(Vec::new, |s| {
        s.contents().map(|(k, n)| (ItemId(k), n)).collect()
    })
}

/// 把 `offered`（物品和件数）尽量装进盘里。返回装好的盘和实际收下的数量；什么都没收下为 `None`。
pub fn portable_store(
    items: &ItemRegistry,
    disk: ItemStack,
    offered: &[(ItemId, u32)],
) -> Option<(ItemStack, Vec<(ItemId, u32)>)> {
    let mut store = read(items, disk)?;
    let mut taken = Vec::new();
    for &(item, count) in offered {
        let put = store.insert(item.0, u64::from(count)).taken;
        if put > 0 {
            taken.push((item, u32::try_from(put).unwrap_or(count)));
        }
    }
    (!taken.is_empty()).then(|| (write(items, disk, &store), taken))
}

/// 从盘里拿走 `gone`，返回拿走之后的盘。
pub fn portable_remove(
    items: &ItemRegistry,
    disk: ItemStack,
    gone: &[(ItemId, u32)],
) -> Option<ItemStack> {
    let mut store = read(items, disk)?;
    for &(item, count) in gone {
        if store.extract(item.0, u64::from(count)) != u64::from(count) {
            return None;
        }
    }
    Some(write(items, disk, &store))
}
