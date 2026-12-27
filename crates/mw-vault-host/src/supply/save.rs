//! 供料清单的存档。

use std::collections::BTreeMap;

use mw_items::ItemRegistry;
use mw_save::{Reader, StateStore, Writer};
use mw_works::Item;
use mw_world::BlockPos;

use super::{named, read_named, write_named, Supply, DOMAIN, VERSION};
use crate::VaultNet;

impl VaultNet {
    pub(crate) fn save_supply(
        &self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
        failed: &mut Vec<String>,
    ) {
        let mut w = Writer::new();
        w.u32(VERSION).u32(self.supply.asks.len() as u32);
        let landed = self.supply.landed.iter().map(|(at, goods)| (at, goods));
        let rows = |w: &mut Writer, at: &BlockPos, goods: &BTreeMap<Item, u64>| {
            w.pos(*at);
            write_named(w, &named(goods.iter().map(|(&i, &n)| (i, n)), items));
        };
        for (at, goods) in &self.supply.asks {
            rows(&mut w, at, goods);
        }
        w.u32(self.supply.landed.len() as u32);
        for (at, goods) in landed {
            rows(&mut w, at, goods);
        }
        if let Err(e) = store.write_state(DOMAIN, &w.finish()) {
            failed.push(format!("{DOMAIN}：{e}"));
        }
    }

    pub(crate) fn load_supply(
        &mut self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
        failed: &mut Vec<String>,
    ) {
        let bytes = store.read_state(DOMAIN).map_err(|e| e.to_string());
        match bytes.and_then(|b| b.map(|b| read(&b, items)).transpose()) {
            Ok(supply) => self.supply = supply.unwrap_or_default(),
            Err(e) => failed.push(format!("{DOMAIN}：{e}")),
        }
    }
}

fn read(bytes: &[u8], items: &ItemRegistry) -> Result<Supply, String> {
    let mut r = Reader::new(bytes);
    if r.u32()? != VERSION {
        return Err("供料存档版本不认识".into());
    }
    let mut rows = || -> Result<Vec<_>, String> {
        let n = r.u32()?;
        let row = |r: &mut Reader<'_>| {
            let at = r.pos()?;
            // 已经不存在的物品丢掉。
            let goods = read_named(r)?.into_iter();
            let goods = goods.filter_map(|(k, n)| Some((items.id(&k)?.0, n)));
            Ok((at, goods.collect::<BTreeMap<Item, u64>>()))
        };
        (0..n).map(|_| row(&mut r)).collect()
    };
    Ok(Supply {
        asks: rows()?.into_iter().collect(),
        landed: rows()?,
    })
}
