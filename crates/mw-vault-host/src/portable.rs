//! 便携存储盘：装在身上的一张盘。拿着右键把主背包（快捷栏以外）里能收的东西收进去，
//! 潜行右键倒回背包。内容记在物品上，规则与普通盘相同（一级盘的种类和总量上限）。

use crate::{Medium, DISK_ENTRY};
use mw_factory_host::FactoryState;
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_mod_vault::disk_for;
use mw_vault::media::Store;
use mw_vault_site::{decode_disk, encode_disk};
use mw_world::{BlockPos, World};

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

/// 便携流体盘的物品登记键。
pub const PORTABLE_FLUID_ITEM: &str = "vault_pocket_disk_fluid";

/// 一个储罐现在装着什么（液体编号和毫升）和容量。
pub type TankNow = (Option<(u32, u32)>, u32);

/// 流体盘和储罐之间搬一次：新的盘内容，以及储罐要放出或收进多少。
pub struct DiskPour {
    /// 搬完之后的盘。
    pub disk: ItemStack,
    /// 液体编号。
    pub fluid: u32,
    /// 毫升。
    pub ml: u32,
}

/// `pour` 为假时把储罐里的液体抽进盘，为真时从盘里倒进储罐。什么都搬不动为 `None`。
pub fn portable_pour(
    items: &ItemRegistry,
    disk: ItemStack,
    (held, capacity): TankNow,
    pour: bool,
) -> Option<DiskPour> {
    let fresh = disk_for("vault_disk_fluid_1")?;
    let mut store = match items.entry(disk, DISK_ENTRY) {
        Some(bytes) => decode_disk(&bytes, &|_| None).ok()?.0,
        None => fresh,
    };
    let (fluid, ml) = if pour {
        let fits = |f: u32| held.is_none_or(|(h, _)| h == f);
        let (fluid, stored) = store.contents().find(|&(f, _)| fits(f))?;
        let room = capacity.saturating_sub(held.map_or(0, |h| h.1));
        let ml = u32::try_from(stored).unwrap_or(u32::MAX).min(room);
        store.extract(fluid, u64::from(ml));
        (fluid, ml)
    } else {
        let (fluid, amount) = held?;
        let taken = store.insert(fluid, u64::from(amount)).taken;
        (fluid, u32::try_from(taken).unwrap_or(amount))
    };
    (ml > 0).then(|| DiskPour {
        disk: write(items, disk, &store),
        fluid,
        ml,
    })
}

/// 储罐 `pos` 现在的样子；那一格不是储罐为 `None`。
pub fn tank_now(factory: &mut FactoryState, world: &World, pos: BlockPos) -> Option<TankNow> {
    let tank = factory.tanks.tank_at(world, pos)?;
    let tank = tank.read().ok()?;
    Some((tank.contents(), tank.capacity()))
}

/// 按 [`portable_pour`] 算出的结果改储罐。
pub fn tank_move(
    factory: &mut FactoryState,
    world: &World,
    pos: BlockPos,
    moved: &DiskPour,
    pour: bool,
) {
    let Some(tank) = factory.tanks.tank_at(world, pos) else {
        return;
    };
    let Ok(mut tank) = tank.write() else { return };
    if pour {
        // 装不装得下算的时候已经看过。
        let _ = tank.fill(moved.fluid, moved.ml);
    } else {
        tank.drain(moved.ml);
    }
}
